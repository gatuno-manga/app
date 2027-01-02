//! What the task of the history keeps, and what each event does to it.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;

use gatuno_content::{ContentError, Loaded, Origin};
use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_progress::{HistoryCursor, HistoryEntry, HistoryPage, UserKey};

use crate::application::latest::{Board, Command, LatestPorts};
use crate::domain::{
    Covers, Found, Known, LATEST_BATCH, LATEST_PAGE, Latest, LatestMore, LatestPhase, LatestRead,
    Missing, Reach, Span, Viewer,
};

/// The books of one request and what came back.
type Books = (Vec<BookId>, Result<Loaded<Found>, ContentError>);
/// The chapters of one request and what came back.
type Chapters = (Vec<ChapterId>, Result<Found, ContentError>);

/// What the server answered for what was missing.
#[derive(Debug, Default)]
pub(super) struct Answered {
    books: Vec<Books>,
    chapters: Vec<Chapters>,
}

async fn ask_books(covers: &dyn Covers, ids: &[BookId]) -> Books {
    (ids.to_vec(), covers.ask_books(ids).await)
}

async fn ask_chapters(covers: &dyn Covers, ids: &[ChapterId]) -> Chapters {
    (ids.to_vec(), covers.ask_chapters(ids).await)
}

/// Asks for what is missing: the books, then the chapters, which are kept with their books.
pub(super) async fn fill(covers: Arc<dyn Covers>, missing: Missing) -> Answered {
    let mut answered = Answered::default();
    for ids in missing.books.chunks(LATEST_BATCH) {
        answered.books.push(ask_books(&*covers, ids).await);
    }
    for ids in missing.chapters.chunks(LATEST_BATCH) {
        answered.chapters.push(ask_chapters(&*covers, ids).await);
    }
    answered
}

/// What is to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    Nothing,
    /// From the newest entry as far down as the screen was.
    Read,
    /// The older days: asked for, or because all that was read is hidden.
    Older,
}

/// Whether the screen is on the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Display {
    Shown,
    Hidden,
}

/// Whether a request got no answer, so that it is made again when the server is back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    Answered,
    Silent,
}

/// The last read of the store that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unread {
    Nothing,
    Newest,
    Older,
}

pub(super) struct Desk {
    ports: LatestPorts,
    board: Arc<Board>,
    user: UserKey,
    entries: Vec<HistoryEntry>,
    next: Option<HistoryCursor>,
    known: Known,
    due: Due,
    display: Display,
    unread: Unread,
    link: Link,
    /// Older days are wanted until more than this many entries show.
    wanting: Option<usize>,
}

impl Desk {
    pub(super) fn new(ports: LatestPorts, board: Arc<Board>, user: UserKey) -> Self {
        Self {
            ports,
            board,
            user,
            entries: Vec::new(),
            next: None,
            known: Known::default(),
            due: Due::Read,
            display: Display::Shown,
            unread: Unread::Nothing,
            link: Link::Answered,
            wanting: None,
        }
    }

    pub(super) fn covers(&self) -> Arc<dyn Covers> {
        Arc::clone(&self.ports.covers)
    }

    /// What to ask the server for now, if anything.
    pub(super) fn missing(&self) -> Option<Missing> {
        let missing = self.known.missing(&self.entries);
        let wanted = self.display == Display::Shown && !missing.is_empty();
        wanted.then_some(missing)
    }

    /// What is to be read now, which is nothing while the screen is not shown.
    const fn take_due(&mut self) -> Due {
        match self.display {
            Display::Shown => std::mem::replace(&mut self.due, Due::Nothing),
            Display::Hidden => Due::Nothing,
        }
    }

    pub(super) fn command(&mut self, command: Command) {
        match command {
            Command::Older => self.due = self.due_older(),
            Command::Retry => self.retry(),
            Command::Shown => self.show(),
            Command::Hidden => self.display = Display::Hidden,
        }
    }

    /// A read from the top already due comes first: the list asks again.
    const fn due_older(&self) -> Due {
        match self.due {
            Due::Read => Due::Read,
            Due::Nothing | Due::Older => Due::Older,
        }
    }

    fn retry(&mut self) {
        self.ask_again();
        self.due = match self.unread {
            Unread::Older => Due::Older,
            Unread::Nothing | Unread::Newest => Due::Read,
        };
    }

    /// Coming back to the page also asks again for what got no answer, once.
    fn show(&mut self) {
        self.display = Display::Shown;
        self.due = Due::Read;
        self.ask_again();
    }

    pub(super) const fn changed(&mut self) {
        self.due = Due::Read;
    }

    /// Only a request that got no answer is repeated when the server is back (#814).
    pub(super) fn reached(&mut self, reach: Reach) {
        let back = reach == Reach::Reachable && self.link == Link::Silent;
        back.then(|| self.ask_again());
    }

    fn ask_again(&mut self) {
        self.link = Link::Answered;
        self.known.unanswered_books.clear();
        self.known.unanswered_chapters.clear();
    }

    /// Another user, or none: nothing of the one before stays.
    pub(super) fn signed(&mut self, user: UserKey) {
        let fresh = Self::new(self.ports.clone(), Arc::clone(&self.board), user);
        let display = self.display;
        *self = Self { display, ..fresh };
        let first = Latest::loading(Viewer::of(&self.user));
        self.board.publish(&self.user, first);
    }

    pub(super) fn apply(&mut self, answered: Answered) {
        let books = answered.books.into_iter();
        books.for_each(|each| apply_books(self, each));
        let chapters = answered.chapters.into_iter();
        chapters.for_each(|each| apply_chapters(self, each));
        self.publish();
    }

    fn failed(&mut self, unread: Unread) {
        self.unread = unread;
        self.publish();
    }

    fn publish(&mut self) {
        let reads = self.known.reads(&self.entries);
        let asks = self.known.asks(&self.entries);
        let next = self.next;
        self.wanting = self
            .wanting
            .filter(|shown| reads.len() <= *shown && next.is_some());
        self.due = due_after(self, (&reads, asks));
        let latest = Latest {
            viewer: Viewer::of(&self.user),
            phase: phase(&reads, (asks, self.unread, self.next)),
            more: more(self.unread, self.next),
            reads,
        };
        self.board.publish(&self.user, latest);
    }
}

/// Older days that add nothing to see, their books being hidden, say nothing: the next ones are
/// read, once the books of these are known.
fn due_after(desk: &Desk, (reads, asks): (&[LatestRead], bool)) -> Due {
    let wanted = reads.is_empty() || desk.wanting.is_some();
    let older = desk.next.is_some() && desk.unread == Unread::Nothing;
    if wanted && older && !asks {
        return Due::Older;
    }
    desk.due
}

/// Reads what is due.
pub(super) async fn catch_up(desk: &mut Desk) {
    loop {
        match desk.take_due() {
            Due::Nothing => return,
            Due::Read => read(desk).await,
            Due::Older => older(desk).await,
        }
    }
}

async fn read(desk: &mut Desk) {
    let span = Span {
        before: None,
        wanted: desk.entries.len().max(LATEST_PAGE),
    };
    let page = desk.ports.history.read(&desk.user, span).await;
    match page {
        Ok(page) => take(desk, (page, Vec::new())).await,
        Err(_) => desk.failed(Unread::Newest),
    }
}

async fn older(desk: &mut Desk) {
    let Some(before) = desk.next else {
        return;
    };
    let span = Span {
        before: Some(before),
        wanted: LATEST_PAGE,
    };
    let shown = desk.known.reads(&desk.entries).len();
    desk.wanting.get_or_insert(shown);
    let page = desk.ports.history.read(&desk.user, span).await;
    let Ok(page) = page else {
        return desk.failed(Unread::Older);
    };
    let above = std::mem::take(&mut desk.entries);
    take(desk, (page, above)).await;
}

/// Puts a page under the entries `above`, with what is stored of it.
async fn take(desk: &mut Desk, (page, above): (HistoryPage, Vec<HistoryEntry>)) {
    let stored = desk.ports.covers.stored(ids_of(&page.entries)).await;
    desk.known.add(stored);
    desk.entries = above;
    append(&mut desk.entries, page.entries);
    desk.next = page.next;
    desk.unread = Unread::Nothing;
    desk.publish();
}

/// Adds the older `page`. A chapter already above stays there only: its row can have moved back
/// in time since it was read, and a chapter has one entry.
fn append(entries: &mut Vec<HistoryEntry>, page: Vec<HistoryEntry>) {
    let above: HashSet<ChapterId> = entries
        .iter()
        .map(|each| each.row.chapter.clone())
        .collect();
    let new = page.into_iter();
    entries.extend(new.filter(|each| !above.contains(&each.row.chapter)));
}

fn ids_of(entries: &[HistoryEntry]) -> Missing {
    Missing {
        books: each_once(entries.iter().map(|entry| &entry.row.book)),
        chapters: each_once(entries.iter().map(|entry| &entry.row.chapter)),
    }
}

/// A book the server answered without is one the user may not see; one that could not be asked
/// for is asked for again later.
fn apply_books(desk: &mut Desk, (ids, answer): Books) {
    let (found, origin) = match answer {
        Ok(loaded) => (loaded.value, Some(loaded.origin)),
        Err(error) => {
            note(desk, link_after(error));
            (Found::default(), None)
        }
    };
    let left_out = without(ids, |book| found.books.contains_key(book));
    desk.known.add(found);
    if origin == Some(Origin::Server) {
        return desk.known.hidden.extend(left_out);
    }
    let saved = (origin == Some(Origin::Cache)).then_some(Link::Silent);
    note(desk, saved);
    desk.known.unsaved.extend(left_out.iter().cloned());
    desk.known.unanswered_books.extend(left_out);
}

fn apply_chapters(desk: &mut Desk, (ids, answer): Chapters) {
    note(
        desk,
        answer.as_ref().err().and_then(|error| link_after(*error)),
    );
    let found = answer.unwrap_or_default();
    let left_out = without(ids, |chapter| found.chapters.contains_key(chapter));
    desk.known.unanswered_chapters.extend(left_out);
    desk.known.add(found);
}

fn without<T>(ids: Vec<T>, found: impl Fn(&T) -> bool) -> Vec<T> {
    ids.into_iter().filter(|each| !found(each)).collect()
}

const fn phase(reads: &[LatestRead], left: (bool, Unread, Option<HistoryCursor>)) -> LatestPhase {
    match (reads.is_empty(), left) {
        (false, _) => LatestPhase::Shown,
        (true, (_, Unread::Newest | Unread::Older, _)) => LatestPhase::Failed,
        (true, (true, Unread::Nothing, _) | (false, Unread::Nothing, Some(_))) => {
            LatestPhase::Loading
        }
        (true, (false, Unread::Nothing, None)) => LatestPhase::Empty,
    }
}

const fn more(unread: Unread, next: Option<HistoryCursor>) -> LatestMore {
    match (next, unread) {
        (None, _) => LatestMore::End,
        (Some(_), Unread::Older) => LatestMore::Failed,
        (Some(_), Unread::Nothing | Unread::Newest) => LatestMore::Older,
    }
}

/// Silent when the server gave no answer: away, or too slow.
const fn link_after(error: ContentError) -> Option<Link> {
    match error {
        ContentError::Offline | ContentError::Failed(ErrorCode::Transient) => Some(Link::Silent),
        ContentError::Failed(_) => None,
    }
}

fn note(desk: &mut Desk, heard: Option<Link>) {
    desk.link = heard.unwrap_or(desk.link);
}

fn each_once<'id, T: Clone + Eq + Hash + 'id>(ids: impl Iterator<Item = &'id T>) -> Vec<T> {
    let mut seen = HashSet::new();
    ids.filter(|each| seen.insert(*each)).cloned().collect()
}
