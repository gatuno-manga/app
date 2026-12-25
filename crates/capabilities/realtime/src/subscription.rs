//! The subscriptions of one connection: which topic goes to which stream, through the decode
//! function its caller gave.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// The decoded messages of one topic, in the order the broker sent them.
///
/// The stream stays open across a reconnect: the client subscribes again to its topic on the new
/// connection. It ends on [`crate::Realtime::disconnect`], when the session ends or changes
/// user, or when the broker grants another subscription to the same topic. Dropping it stops
/// the decoding; the broker keeps the subscription until the connection ends.
#[derive(Debug)]
pub struct Subscription<T> {
    receiver: UnboundedReceiver<T>,
}

impl<T> Subscription<T> {
    pub(super) const fn new(receiver: UnboundedReceiver<T>) -> Self {
        Self { receiver }
    }

    /// The next decoded message. `None` once the stream has ended.
    pub async fn next(&mut self) -> Option<T> {
        self.receiver.recv().await
    }
}

/// What happened to one payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Delivery {
    /// It went to the stream.
    Handled,
    /// The decode function rejected it.
    Rejected,
    /// Nobody reads the stream any more.
    Unread,
}

/// One payload to its stream.
pub(super) type Sink = Arc<dyn Fn(&[u8]) -> Delivery + Send + Sync>;

/// The sink of a stream: a payload the decode function rejects is dropped, and the stream
/// stays open.
pub(super) fn sink_of<T, F>(decode: F, sender: UnboundedSender<T>) -> Sink
where
    T: Send + 'static,
    F: Fn(&[u8]) -> Option<T> + Send + Sync + 'static,
{
    Arc::new(
        move |payload| match decode(payload).map(|message| sender.send(message)) {
            Some(Err(_)) => Delivery::Unread,
            Some(Ok(())) => Delivery::Handled,
            None => Delivery::Rejected,
        },
    )
}

/// The sinks of one topic: the one that gets its messages, and one that waits for the broker
/// to grant its subscription.
#[derive(Default)]
struct Slot {
    active: Option<Sink>,
    staged: Option<Sink>,
}

fn is_same(held: Option<&Sink>, sink: &Sink) -> bool {
    held.is_some_and(|held| Arc::ptr_eq(held, sink))
}

type Slots = HashMap<String, Slot>;

/// The sink a message of the topic goes to: the granted one, or else the one that waits, so
/// that a first subscription misses nothing the broker sends right after its grant.
fn target_in(slots: &Slots, topic: &str) -> Option<Sink> {
    let slot = slots.get(topic)?;
    slot.active
        .as_ref()
        .or(slot.staged.as_ref())
        .map(Arc::clone)
}

/// Makes the waiting sink the one of the topic. The sink the topic had is dropped, which ends
/// its stream.
fn promote_in(slots: &mut Slots, topic: &str, sink: &Sink) {
    let staged = slots
        .get_mut(topic)
        .filter(|slot| is_same(slot.staged.as_ref(), sink));
    if let Some(slot) = staged {
        slot.active = slot.staged.take();
    }
}

fn remove_in(slots: &mut Slots, topic: &str, sink: &Sink) {
    if let Some(slot) = slots.get_mut(topic) {
        slot.active.take_if(|held| Arc::ptr_eq(held, sink));
        slot.staged.take_if(|held| Arc::ptr_eq(held, sink));
    }
    slots.retain(|_, slot| slot.active.is_some() || slot.staged.is_some());
}

/// The topics of one connection. Matching is exact: a topic is a name, never a filter.
#[derive(Default)]
pub(super) struct Routes {
    slots: Mutex<Slots>,
}

impl std::fmt::Debug for Routes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Routes")
    }
}

impl Routes {
    fn lock(&self) -> MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `sink` in wait on `topic`, for a subscription the broker has not granted yet. The
    /// sink the topic has keeps its messages meanwhile.
    pub(super) fn stage(&self, topic: &str, sink: Sink) {
        self.lock().entry(topic.to_owned()).or_default().staged = Some(sink);
    }

    /// The broker granted the subscription of `sink`: it takes the topic over.
    pub(super) fn promote(&self, topic: &str, sink: &Sink) {
        promote_in(&mut self.lock(), topic, sink);
    }

    /// Takes `sink` off `topic`, waiting or not; another sink of the topic stays.
    pub(super) fn remove(&self, topic: &str, sink: &Sink) {
        remove_in(&mut self.lock(), topic, sink);
    }

    /// Ends every stream.
    pub(super) fn clear(&self) {
        self.lock().clear();
    }

    /// The topics with a granted subscription, to subscribe to again on a new connection.
    pub(super) fn topics(&self) -> Vec<String> {
        let slots = self.lock();
        let mut topics: Vec<String> = slots
            .iter()
            .filter(|(_, slot)| slot.active.is_some())
            .map(|(topic, _)| topic.clone())
            .collect();
        drop(slots);
        topics.sort();
        topics
    }

    /// Ends the stream of `topic`, for a subscription the broker refused on a reconnect.
    pub(super) fn drop_topic(&self, topic: &str) {
        self.lock().remove(topic);
    }

    /// Hands a payload to the stream of its topic. A message on a topic nobody subscribed to,
    /// and a payload the decode function rejects, are dropped and logged with the kind of the
    /// topic, never its text or the content. The decode function runs outside the lock.
    pub(super) fn deliver(&self, topic: &str, payload: &[u8]) {
        let sink = target_in(&self.lock(), topic);
        let delivery = sink.map(|sink| (sink(payload), sink));
        match delivery {
            None => log_foreign(topic),
            Some((Delivery::Rejected, _)) => log_rejected(topic),
            Some((Delivery::Unread, sink)) => self.remove(topic, &sink),
            Some((Delivery::Handled, _)) => (),
        }
    }
}

/// The kinds of the topics the api publishes, each with what is before and after the id. The api
/// builds them in `common/domain/constants/mqtt-topics.constant.ts` and
/// `interactions/application/use-cases/get-mqtt-topics.use-case.ts`.
const KINDS: [(&str, &str, &str); 5] = [
    ("reading-progress", "users/", "/reading-progress"),
    ("notifications", "users/", "/notifications"),
    ("book", "books/events/book/", ""),
    ("chapter", "books/events/chapter/", ""),
    ("admin", "books/events/admin", ""),
];

/// What a topic is about, for the log. A topic holds the id of a user, so its text is never
/// logged; one of an unknown form is `other`.
pub(super) fn kind_of(topic: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(_, start, end)| topic.starts_with(start) && topic.ends_with(end))
        .map_or("other", |(kind, ..)| *kind)
}

fn log_foreign(topic: &str) {
    let kind = kind_of(topic);
    tracing::warn!(kind, "dropped a message on a topic nobody subscribed to");
}

fn log_rejected(topic: &str) {
    let kind = kind_of(topic);
    tracing::warn!(kind, "dropped a payload the decode function rejected");
}

#[cfg(test)]
mod tests {
    use super::kind_of;

    #[test]
    fn a_kind_never_holds_the_id_of_the_topic() {
        let topics = [
            "users/some-id/reading-progress",
            "users/some-id/notifications",
            "books/events/book/some-id",
            "books/events/chapter/some-id",
            "books/events/admin",
            "users/some-id/new",
            "",
        ];
        let kinds = [
            "reading-progress",
            "notifications",
            "book",
            "chapter",
            "admin",
            "other",
            "other",
        ];
        assert_eq!(topics.map(kind_of), kinds);
    }
}
