//! What keeps an open chapter true while the screen is on it: the source of its pages, the
//! availability of its neighbours (`READ-O5`) and, for a downloaded chapter, the refresh of its
//! links from the server (`READ-C28`).
//!
//! One task per opened chapter, ended with it. The task never probes the server on its own: it
//! reads the reachability of `http` and the records of the downloads, and wakes on their
//! changes.

use std::future::pending;

use gatuno_core::{Ask, ChapterId};
use tokio::sync::watch;

use crate::application::session::{Ports, named, neighbours_of};
use crate::domain::{ChapterName, Held, Links, Neighbours, Reach, Source, Watcher};

/// Whether the links of the chapter are to be read from the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refresh {
    /// They came from a copy on this device: read them from the server when it answers.
    Wanted,
    /// They came from the server just now.
    NotWanted,
}

/// What the task found, to be put in the state of a loaded chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Update {
    /// Where the pages come from now.
    pub(super) source: Source,
    /// The neighbours now.
    pub(super) neighbours: Neighbours,
    /// The saved names of the next one.
    pub(super) next: Option<ChapterName>,
}

/// What the task is built from.
#[derive(Debug)]
pub(super) struct Live {
    /// The ports of the session.
    pub(super) ports: Ports,
    /// The open chapter.
    pub(super) chapter: ChapterId,
    /// The links it opened with.
    pub(super) links: Links,
    /// Whether to refresh them.
    pub(super) refresh: Refresh,
    /// The source of its pages, as the session moves it.
    pub(super) source: watch::Receiver<Source>,
    /// The saved names of the next chapter it opened with.
    pub(super) next: Option<ChapterName>,
}

/// What woke the task.
enum Wake {
    Reach(Reach),
    Source,
    Held,
    /// The session is gone.
    Gone,
}

struct Keeper {
    live: Live,
    reach: Watcher<Reach>,
    previous: Option<Watcher<Held>>,
    next: Option<Watcher<Held>>,
}

/// Publishes the state of the chapter each time something it depends on changes, until the
/// session is gone. The first publication is the state the chapter opened with, unless the links
/// are refreshed at once.
pub(super) async fn keep(live: Live, publish: impl Fn(Update) + Send + Sync) {
    let reach = live.ports.server.watch();
    let mut keeper = Keeper {
        live,
        reach,
        previous: None,
        next: None,
    };
    while !matches!(keeper.step(&publish).await, Wake::Gone) {}
}

/// The links the server has now, when a copy on this device is to be checked against it and the
/// server answers. No answer says nothing new, so it is tried again at the next reconnect.
async fn fresh_links(ports: &Ports, chapter: &ChapterId, due: (Refresh, Reach)) -> Option<Links> {
    match due {
        (Refresh::Wanted, Reach::Reachable) => read_links(ports, chapter).await,
        _ => None,
    }
}

async fn read_links(ports: &Ports, chapter: &ChapterId) -> Option<Links> {
    let asked = ports.manifests.manifest(chapter, Ask::ServerOnly);
    Some(Links::of(&asked.await.ok()?.value))
}

impl Keeper {
    async fn step(&mut self, publish: &(impl Fn(Update) + Sync)) -> Wake {
        self.refresh_links().await;
        self.rename().await;
        self.rewatch();
        publish(self.update());
        self.wake().await
    }

    fn update(&self) -> Update {
        let live = &self.live;
        Update {
            source: *live.source.borrow(),
            neighbours: neighbours_of(&live.ports, &live.links),
            next: live.next.clone(),
        }
    }

    /// `READ-C28`: the links of a downloaded chapter are read from the server while it answers.
    async fn refresh_links(&mut self) {
        let due = (self.live.refresh, self.reach.current());
        let fresh = fresh_links(&self.live.ports, &self.live.chapter, due).await;
        self.adopt(fresh);
    }

    fn adopt(&mut self, fresh: Option<Links>) {
        let refresh = fresh
            .as_ref()
            .map_or(self.live.refresh, |_| Refresh::NotWanted);
        self.live.links = fresh.unwrap_or_else(|| std::mem::take(&mut self.live.links));
        self.live.refresh = refresh;
    }

    /// Reads the names again when the links name another next chapter than the one named.
    async fn rename(&mut self) {
        let live = &mut self.live;
        let link = live.links.next.as_ref();
        live.next = name_of(&live.ports, live.next.take(), link).await;
    }

    /// Watches the downloads of the two neighbours the links name now.
    fn rewatch(&mut self) {
        let ports = &self.live.ports;
        let watch =
            |link: &Option<ChapterId>| link.as_ref().map(|each| ports.downloads.watch_held(each));
        self.previous = watch(&self.live.links.previous);
        self.next = watch(&self.live.links.next);
    }

    async fn wake(&mut self) -> Wake {
        let woke = tokio::select! {
            value = never_ends(&mut self.reach) => Wake::Reach(value),
            moved = self.live.source.changed() => moved.map_or(Wake::Gone, |()| Wake::Source),
            _ = held_changed(&mut self.previous) => Wake::Held,
            _ = held_changed(&mut self.next) => Wake::Held,
        };
        self.live.refresh = match woke {
            Wake::Reach(Reach::Reachable) => Refresh::Wanted,
            _ => self.live.refresh,
        };
        woke
    }
}

/// `known` when it names the chapter of `link`, else what is saved of that one.
async fn name_of(
    ports: &Ports,
    known: Option<ChapterName>,
    link: Option<&ChapterId>,
) -> Option<ChapterName> {
    match known {
        Some(each) if Some(&each.chapter_id) == link => Some(each),
        _ => named(ports, link.cloned()).await,
    }
}

/// The next value of a watcher; when its source is gone it waits for ever, so the task is
/// ended by the screen and does not spin.
async fn never_ends<T: Send>(watcher: &mut Watcher<T>) -> T {
    match watcher.changed().await {
        Some(value) => value,
        None => pending().await,
    }
}

async fn held_changed(watcher: &mut Option<Watcher<Held>>) -> Held {
    match watcher {
        Some(each) => never_ends(each).await,
        None => pending().await,
    }
}
