//! The rules of `preferences` and the network of `device`, and the book types of `content`.

use std::sync::Arc;

use gatuno_content::{BookType as Cached, Content};
use gatuno_core::ChapterId;
use gatuno_device::{Device, Network, NetworkKind, Watch as NetworkWatch};
use gatuno_preferences::{BookType, DownloadRules, Settings, Watch as RulesWatch};

use crate::domain::{Bearer, Kinds, Policy, PolicyWatch, PortFuture, Terms};

const fn bearer_of(kind: NetworkKind) -> Bearer {
    match kind {
        NetworkKind::Unmetered => Bearer::Unmetered,
        NetworkKind::Metered => Bearer::Metered,
        NetworkKind::None => Bearer::Absent,
    }
}

/// The download rules of the settings and the network the shell reports.
#[derive(Debug, Clone)]
pub struct DevicePolicy {
    settings: Arc<Settings>,
    device: Arc<Device>,
}

impl DevicePolicy {
    /// The policy over the settings and the device.
    #[must_use]
    pub const fn new(settings: Arc<Settings>, device: Arc<Device>) -> Self {
        Self { settings, device }
    }
}

impl Policy for DevicePolicy {
    fn current(&self) -> Terms {
        Terms {
            rules: self.settings.downloads().get(),
            bearer: bearer_of(self.device.network().current().kind),
        }
    }

    fn watch(&self) -> Box<dyn PolicyWatch> {
        Box::new(Watching {
            rules: self.settings.downloads().subscribe(),
            network: self.device.network(),
            settings: Arc::clone(&self.settings),
            device: Arc::clone(&self.device),
        })
    }
}

#[derive(Debug)]
struct Watching {
    rules: RulesWatch<DownloadRules>,
    network: NetworkWatch<Network>,
    settings: Arc<Settings>,
    device: Arc<Device>,
}

/// A source that is gone never changes again: the wait goes on for ever instead of spinning.
async fn stay_while_gone(seen: Option<()>) {
    match seen {
        Some(()) => {}
        None => std::future::pending().await,
    }
}

impl Watching {
    async fn next(&mut self) -> Terms {
        let moved = tokio::select! {
            seen = self.rules.changed() => seen.map(drop),
            seen = self.network.changed() => seen.map(drop),
        };
        stay_while_gone(moved).await;
        DevicePolicy::new(Arc::clone(&self.settings), Arc::clone(&self.device)).current()
    }
}

impl PolicyWatch for Watching {
    fn changed(&mut self) -> PortFuture<'_, Terms> {
        Box::pin(self.next())
    }
}

/// The book types of the cache of `content`.
#[derive(Debug, Clone)]
pub struct ContentKinds {
    content: Arc<Content>,
}

impl ContentKinds {
    /// The kinds over the content object.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

const fn kind_of(cached: Cached) -> BookType {
    match cached {
        Cached::Manga => BookType::Manga,
        Cached::Manhwa => BookType::Manhwa,
        Cached::Manhua => BookType::Manhua,
        Cached::Book => BookType::Book,
        Cached::Other => BookType::Other,
    }
}

impl Kinds for ContentKinds {
    fn book_type_of(&self, chapter: &ChapterId) -> BookType {
        let book = self.content.chapter(chapter).ok().flatten();
        let book = book.and_then(|each| self.content.book(&each.book_id).ok().flatten());
        book.and_then(|each| each.book_type)
            .map_or(BookType::Other, kind_of)
    }
}
