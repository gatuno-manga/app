//! The rules of `preferences` and the network of `device`, and the book types of `content`.

use std::sync::Arc;

use gatuno_content::{BookType as Cached, Content};
use gatuno_core::{BookId, ChapterId};
use gatuno_device::{Device, Network, NetworkKind, Watch as NetworkWatch};
use gatuno_preferences::{BookType, DownloadRules, Settings, Watch as RulesWatch};

use crate::domain::{Bearer, Kinds, Policy, PolicyWatch, PortFuture, Records, Terms};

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

impl Watching {
    /// Wakes on a change of the rules or of the network. Neither source can close while this
    /// handle lives: it holds the `Arc`s of the settings and the device that own the senders, so
    /// a `None` from a watch cannot happen and the value is ignored.
    async fn next(&mut self) -> Terms {
        tokio::select! {
            _ = self.rules.changed() => {}
            _ = self.network.changed() => {}
        }
        DevicePolicy::new(Arc::clone(&self.settings), Arc::clone(&self.device)).current()
    }
}

impl PolicyWatch for Watching {
    fn changed(&mut self) -> PortFuture<'_, Terms> {
        Box::pin(self.next())
    }
}

/// The book types of the cache of `content`.
///
/// A chapter the check of new chapters queued is not in that cache, so its book is read from its
/// record (#570): the rule of its type applies from the first file.
#[derive(Debug, Clone)]
pub struct ContentKinds {
    content: Arc<Content>,
    records: Arc<dyn Records>,
}

impl ContentKinds {
    /// The kinds over the content object and the records of the downloads.
    #[must_use]
    pub const fn new(content: Arc<Content>, records: Arc<dyn Records>) -> Self {
        Self { content, records }
    }

    fn book_of(&self, chapter: &ChapterId) -> Option<BookId> {
        let cached = self.content.chapter(chapter).ok().flatten();
        let recorded = || self.records.get(chapter).ok().flatten();
        cached
            .map(|each| each.book_id)
            .or_else(|| recorded().map(|each| each.book))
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

/// A lookup that fails (the cache cannot answer) or a book this device has not cached gives
/// [`BookType::Other`], so such a chapter follows the "other" rule, as an untyped book does.
impl Kinds for ContentKinds {
    fn book_type_of(&self, chapter: &ChapterId) -> BookType {
        let book = self
            .book_of(chapter)
            .and_then(|each| self.content.book(&each).ok().flatten());
        book.and_then(|each| each.book_type)
            .map_or(BookType::Other, kind_of)
    }
}
