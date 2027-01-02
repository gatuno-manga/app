//! The tag and author lists behind the filter: what the sheet offers and the chips are named by.
//!
//! A list is loaded when the sheet opens, or when an applied filter needs its names, and is kept
//! while the user stays the same. One that failed, or came from the stored copy, is asked for
//! again the next time the sheet opens, and one that ended without the server when it answers
//! again (`BOOK-O6`). The lists depend on who is signed in, so a change of
//! user drops them at once, and an answer asked for under another session scope is thrown away.

use std::sync::Arc;

use gatuno_content::{ContentError, Loaded, Named, Origin};
use tokio::task::JoinHandle;

use super::filters::redraw;
use super::offline::{Since, without_server};
use super::screen::{Current, Scopes, Shared, since, when_open};
use crate::domain::{Failure, Filter, LabelKind, Names, Options};

/// Where the options held came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// There are none.
    Nothing,
    /// The copy on this device.
    Copy,
    /// The server.
    Fresh,
}

/// How the last request for a list ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Without the server: a reconnect asks again.
    Offline,
    /// Any other way, or not at all.
    Otherwise,
}

/// One list and the request for it.
#[derive(Debug)]
pub(super) struct Shelf {
    options: Options,
    /// Counts the changes of the options.
    revision: u64,
    held: Held,
    ended: Ended,
    /// Counts the requests, so an answer to an older one cannot publish.
    generation: u64,
    job: Option<JoinHandle<()>>,
}

impl Shelf {
    pub(super) const fn new() -> Self {
        Self {
            options: Options::Loading,
            revision: 0,
            held: Held::Nothing,
            ended: Ended::Otherwise,
            generation: 0,
            job: None,
        }
    }

    /// Ends the request in flight.
    pub(super) fn cancel(&mut self) {
        let job = self.job.take();
        job.iter().for_each(JoinHandle::abort);
        self.generation = self.generation.saturating_add(1);
    }

    /// Replaces the options: the one place that does.
    fn put(&mut self, options: Options) {
        self.options = options;
        self.revision = self.revision.saturating_add(1);
    }

    /// Drops the options: they are of a user who is gone.
    fn forget(&mut self) {
        self.cancel();
        self.put(Options::Loading);
        self.held = Held::Nothing;
        self.ended = Ended::Otherwise;
    }
}

/// Both lists.
#[derive(Debug)]
pub(super) struct Shelves {
    tags: Shelf,
    authors: Shelf,
}

impl Shelves {
    pub(super) const fn new() -> Self {
        Self {
            tags: Shelf::new(),
            authors: Shelf::new(),
        }
    }

    const fn shelf(&mut self, kind: LabelKind) -> &mut Shelf {
        match kind {
            LabelKind::Tags => &mut self.tags,
            LabelKind::Authors => &mut self.authors,
        }
    }

    /// Ends the requests in flight.
    pub(super) fn cancel(&mut self) {
        self.tags.cancel();
        self.authors.cancel();
    }

    /// Grows with each change of either list.
    pub(super) const fn revision(&self) -> u64 {
        self.tags.revision.saturating_add(self.authors.revision)
    }

    /// The names of the ids.
    pub(super) const fn names(&self) -> Names<'_> {
        Names {
            tags: &self.tags.options,
            authors: &self.authors.options,
        }
    }
}

const KINDS: [LabelKind; 2] = [LabelKind::Tags, LabelKind::Authors];

/// Loads the lists the sheet offers, those that are not here fresh from the server.
pub(super) fn load_for_sheet(shared: &Arc<Shared>, current: &mut Current) {
    ask_where(shared, current, |shelf| shelf.held != Held::Fresh);
}

/// Loads again the lists that failed.
pub(super) fn retry_failed(shared: &Arc<Shared>, current: &mut Current) {
    let failed = |shelf: &Shelf| matches!(shelf.options, Options::Failed(_));
    ask_where(shared, current, failed);
    redraw(shared, current);
}

/// Loads again the lists that ended without the server, when something on screen needs them. The
/// others wait for the sheet.
pub(super) fn reconnected(shared: &Arc<Shared>, current: &mut Current) {
    let mut kinds = KINDS.to_vec();
    kinds.retain(|kind| {
        current.shelves.shelf(*kind).ended == Ended::Offline && is_needed(current, *kind)
    });
    if kinds.is_empty() {
        return;
    }
    for kind in kinds {
        ask(shared, current, kind);
    }
    redraw(shared, current);
}

/// Whether the sheet is open or an applied filter needs the names of the list.
const fn is_needed(current: &Current, kind: LabelKind) -> bool {
    current.draft.is_some() || names_one_of(&current.query.filter, kind)
}

fn ask_where(shared: &Arc<Shared>, current: &mut Current, wanted: fn(&Shelf) -> bool) {
    let mut kinds = KINDS.to_vec();
    kinds.retain(|kind| wanted(current.shelves.shelf(*kind)));
    for kind in kinds {
        ask(shared, current, kind);
    }
}

/// Drops the lists of the user who is gone, and loads those the new one needs now: both while the
/// sheet is open, else the ones that name an applied filter.
pub(super) fn change_user(shared: &Arc<Shared>, current: &mut Current) {
    let mut kinds = KINDS.to_vec();
    for kind in KINDS {
        current.shelves.shelf(kind).forget();
    }
    kinds.retain(|kind| is_needed(current, *kind));
    for kind in kinds {
        ask(shared, current, kind);
    }
}

const fn names_one_of(filter: &Filter, kind: LabelKind) -> bool {
    match kind {
        LabelKind::Tags => !filter.tags.ids.is_empty() || !filter.excluded_tags.ids.is_empty(),
        LabelKind::Authors => !filter.authors.ids.is_empty(),
    }
}

/// Asks for a list, unless a request for it runs. Options that are here stay until the answer.
fn ask(shared: &Arc<Shared>, current: &mut Current, kind: LabelKind) {
    let reconnects = current.reconnects;
    let shelf = current.shelves.shelf(kind);
    if shelf.job.is_some() {
        return;
    }
    if shelf.held == Held::Nothing {
        shelf.put(Options::Loading);
    }
    shelf.generation = shelf.generation.saturating_add(1);
    let job = Job {
        kind,
        generation: shelf.generation,
        reconnects,
    };
    let loading = load(Arc::clone(shared), job);
    shelf.job = Some(shared.runtime.spawn(loading));
}

/// One request.
#[derive(Debug, Clone, Copy)]
struct Job {
    kind: LabelKind,
    generation: u64,
    /// The count of reconnects when it started.
    reconnects: u64,
}

type Answer = Result<Loaded<Vec<Named>>, ContentError>;

async fn load(shared: Arc<Shared>, job: Job) {
    // The scope is read here and never under the lock the commands take: it can wait.
    let asked = shared.ports.scope.current();
    let answer = shared.ports.labels.list(job.kind).await;
    let now = shared.ports.scope.current();
    let scopes = Scopes { asked, now };
    when_open(&shared, |current| {
        settle(&shared, current, (job, &scopes, answer));
    });
}

fn settle(
    shared: &Arc<Shared>,
    current: &mut Current,
    (job, scopes, answer): (Job, &Scopes, Answer),
) {
    let missed = without_server(&answer) && since(current, job.reconnects) == Since::Reconnected;
    let shelf = current.shelves.shelf(job.kind);
    if shelf.generation != job.generation {
        return;
    }
    // The handle is this task's own: dropping it detaches, it does not abort.
    shelf.job = None;
    if scopes.agree(None) {
        accept(shelf, answer);
    } else {
        shelf.forget();
    }
    // Missed: the server answers again since the request started, and it ended without it.
    if missed || !scopes.agree(None) {
        ask(shared, current, job.kind);
    }
    redraw(shared, current);
}

/// Puts the answer on the shelf. A failure does not take away options that are here.
fn accept(shelf: &mut Shelf, answer: Answer) {
    shelf.ended = if without_server(&answer) {
        Ended::Offline
    } else {
        Ended::Otherwise
    };
    match answer {
        Ok(loaded) => {
            shelf.held = match loaded.origin {
                Origin::Server => Held::Fresh,
                Origin::Cache | Origin::Limited => Held::Copy,
            };
            shelf.put(Options::Ready(loaded.value.into()));
        }
        Err(error) if shelf.held == Held::Nothing => {
            shelf.put(Options::Failed(Failure::from(error)));
        }
        Err(_) => {}
    }
}
