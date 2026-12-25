//! The downloads object: the queue of chapters, as the book details, the settings and the
//! reader see it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::CoverKeeper;
use gatuno_core::{BookId, ChapterId};
use tokio::sync::watch;

use crate::application::ended::{Counting, Ended};
use crate::application::seen::Seen;
use crate::application::watch::{Reader, Watch};
use crate::domain::{
    Catalog, CatalogPage, Change, DownloadError, Event, FileName, FileRecord, Files, Finished,
    Owner, Record, Records, Request, Selection, Source, State, StoreFailure, Summary, Totals, Work,
    event, request,
};

/// The one pin key every download carried before the pins were per owner (#766): a release of it
/// would have dropped the cover for every user, so the reconcile lets it go for the books that
/// have a record.
pub(super) const LEGACY_PIN: &str = "download";

/// Whose pin the cover of a downloaded book carries (`DOWN-C19`): one key per owner, so that the
/// last download of one user does not unpin a book another user still has downloads of (#766).
pub(super) fn pin_key(owner: &Owner) -> String {
    format!("{LEGACY_PIN}:{}", owner.as_text())
}

/// What the object is built over.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The records.
    pub records: Arc<dyn Records>,
    /// The chapters of `content`.
    pub catalog: Arc<dyn Catalog>,
    /// The files on the disk.
    pub files: Arc<dyn Files>,
    /// The cover pins of `content`.
    pub covers: Arc<dyn CoverKeeper>,
}

/// A chapter and what it already has: the chapter id, and its record when it has one.
#[derive(Debug)]
struct Slot<'chapter> {
    chapter: &'chapter ChapterId,
    /// The book, when the caller knows it and the cache of `content` may not (#570).
    book: Option<&'chapter BookId>,
    current: Option<Record>,
}

/// What a request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Applied {
    /// How many chapters changed state or were created or removed; the chapters the request
    /// did not apply to are not counted.
    pub changed: u32,
}

/// The downloads of this device: records, the state machine and the rules around them.
///
/// Who may start a download is decided here and nowhere else (`DOWN-G6`): v0.4.1 refused a
/// guest, and triage #543 turned that into a fix, so a guest queues chapters with the same
/// queue and rules as a signed-in user. There is no sign-in check to make. The records
/// outlive sign-out.
#[derive(Debug)]
pub struct Downloads {
    pub(super) ports: Ports,
    /// The records as a reader sees them, with the files checked (#852).
    pub(super) seen: Seen,
    writing: Mutex<()>,
    revision: watch::Sender<u64>,
    /// What the runs of the engine ended (#826).
    pub(super) counting: Counting,
}

impl Downloads {
    /// The object over its ports.
    #[must_use]
    pub fn new(ports: Ports) -> Self {
        let (revision, _) = watch::channel(0);
        let seen = Seen::new(Arc::clone(&ports.records), Arc::clone(&ports.files));
        Self {
            ports,
            seen,
            writing: Mutex::new(()),
            revision,
            counting: Counting::default(),
        }
    }

    /// The records, for the adapters built over the same ones.
    pub(crate) fn records(&self) -> Arc<dyn Records> {
        Arc::clone(&self.ports.records)
    }

    /// One writer at a time, so that a read and the write that follows it see the same record.
    pub(super) fn writing(&self) -> MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A handle that sees every change to a record, for the engine.
    pub(super) fn subscribe(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    /// Tells every watcher that a record may have changed.
    pub(super) fn touched(&self) {
        self.revision
            .send_modify(|count| *count = count.saturating_add(1));
    }

    /// Applies a request to a selection (`DOWN-C1`, `DOWN-C4`): download, pause, resume, retry or
    /// delete, for a chapter, several chapters or a whole book. A chapter the request does not
    /// fit is left as it is. Downloading a whole book queues every chapter the server lists,
    /// loaded or not, by paging the chapter list of `content` (`DOWN-C3`).
    ///
    /// The files of a download that is removed go with it, unless another owner has a record of
    /// the chapter, whose files they are too (#765), and so does the pin of the cover of its book
    /// when it was the last of the owner. A transfer of that chapter that is still running finds
    /// its record gone and drops its work.
    ///
    /// # Errors
    /// [`DownloadError::UnknownChapter`] for a chapter this device never saw;
    /// [`DownloadError::NeedsConnection`] for a whole book while the server cannot be reached
    /// (`DOWN-O2`); [`DownloadError::Catalog`] and [`DownloadError::Store`] otherwise. The
    /// chapters before the one that failed keep the change.
    pub async fn apply(
        &self,
        asked: Request,
        selection: &Selection,
    ) -> Result<Applied, DownloadError> {
        let chapters = self.chapters_of(asked, selection).await?;
        chapters
            .iter()
            .try_fold(Applied::default(), self.step(asked))
    }

    /// Queues the chapters of a book the caller names, for the check of new chapters (`DOWN-C15`):
    /// their own rows may not be in the cache of `content` yet, so the book is given and must be
    /// there. A chapter that has a record is left as it is.
    ///
    /// # Errors
    /// [`DownloadError::UnknownChapter`] when the book is not in the cache;
    /// [`DownloadError::Store`] otherwise. The chapters before the one that failed are queued.
    pub fn queue_for(
        &self,
        book: &BookId,
        chapters: &[ChapterId],
    ) -> Result<Applied, DownloadError> {
        queue_all(self, book, chapters)
    }

    /// Removes the records of chapters the check queued, with their files, when its ledger write
    /// found the book turned off meanwhile.
    pub(super) fn discard(&self, chapters: &[ChapterId]) -> Result<(), DownloadError> {
        chapters
            .iter()
            .try_for_each(|chapter| self.apply_one(Request::Delete, chapter).map(drop))
    }

    /// Pauses every chapter that is queued or running: what cancelling the notification does
    /// (`DOWN-C10`). The files a chapter finished stay.
    ///
    /// # Errors
    /// As [`Downloads::apply`].
    pub async fn pause_active(&self) -> Result<Applied, DownloadError> {
        let active = self.queue()?.into_iter().filter(is_active);
        let chapters = active.map(|record| record.chapter).collect();
        self.apply(Request::Pause, &Selection::Chapters(chapters))
            .await
    }

    /// Applies the request to one more chapter and counts it when it did something.
    fn step(
        &self,
        asked: Request,
    ) -> impl Fn(Applied, &ChapterId) -> Result<Applied, DownloadError> + '_ {
        move |done, chapter| self.apply_one(asked, chapter).map(|made| done.with(made))
    }

    async fn chapters_of(
        &self,
        asked: Request,
        selection: &Selection,
    ) -> Result<Vec<ChapterId>, DownloadError> {
        match (selection, asked) {
            (Selection::Chapters(chapters), _) => Ok(chapters.clone()),
            (Selection::Book(book), Request::Download) => listed(&*self.ports.catalog, book).await,
            (Selection::Book(book), _) => recorded(&*self.ports.records, book),
        }
    }

    fn apply_one(&self, asked: Request, chapter: &ChapterId) -> Result<Change, DownloadError> {
        let _writing = self.writing();
        // What the user acts on is what was shown: a chapter that lost a file resumes, also before
        // the check of the start got to it (#852).
        let current = self.seen.get(chapter)?;
        let change = request(current.as_ref().map(|record| record.state), asked);
        match change {
            Change::Set(state) => self.set(
                Slot {
                    chapter,
                    book: None,
                    current,
                },
                state,
            )?,
            Change::Remove => self.remove(chapter, current)?,
            Change::Keep => return Ok(change),
        }
        self.touched();
        Ok(change)
    }

    fn set(&self, slot: Slot<'_>, state: State) -> Result<(), DownloadError> {
        self.forget_counts();
        let created = slot.current.is_none();
        let record = match slot.current {
            Some(record) => Record { state, ..record },
            None => self.fresh((slot.chapter, slot.book), state)?,
        };
        let saved = self.ports.records.save(&record);
        // A record that was not written leaves no download, so the pin `fresh` took goes back.
        let undo = saved.is_err() && created;
        undo.then(|| release(&self.ports, &record.book))
            .into_iter()
            .for_each(drop);
        saved?;
        self.counting.note(&record.chapter, state);
        Ok(())
    }

    /// Drops the counts a run left when the queue ended with none live, such as the last held chapter
    /// paused by the user: what is queued now is of another run (#826).
    fn forget_counts(&self) {
        let over = self.counting.is_left_over() && !self.is_active();
        over.then(|| self.counting.take())
            .into_iter()
            .for_each(drop);
    }

    /// Whether a chapter is queued, held or running; a store that cannot answer says yes, so that
    /// nothing is told or dropped on a guess.
    fn is_active(&self) -> bool {
        let all = self.ports.records.all();
        all.map_or(true, |records| records.iter().any(is_active))
    }

    /// What the run ended, for the engine as it returns: none while the queue still has a chapter
    /// queued, held or running, since the run goes on then. Under the lock of the writers, so a
    /// chapter queued meanwhile is either of this run or of the next.
    pub(super) fn take_ended(&self) -> Ended {
        let _writing = self.writing();
        let over = (!self.is_active()).then(|| self.counting.take());
        over.unwrap_or_default()
    }

    /// A record for a chapter with none: its book is looked up, and the cover of the book is
    /// pinned for the downloads (`DOWN-C19`).
    fn fresh(
        &self,
        (chapter, known): (&ChapterId, Option<&BookId>),
        state: State,
    ) -> Result<Record, DownloadError> {
        let book = match known {
            Some(given) => given.clone(),
            None => self
                .ports
                .catalog
                .book_of(chapter)?
                .ok_or(DownloadError::UnknownChapter)?,
        };
        let key = pin_key(&self.ports.records.owner());
        self.ports
            .covers
            .pin(&book, &key)
            .map_err(|_| StoreFailure)?;
        // A sign-out or a change of user wipes the books and the covers without this lock. If it
        // ran between the lookup and the pin, the pin landed on a book that is gone and a record
        // would point at a chapter `content` no longer has: look again, and give the pin back,
        // whether the second look found nothing or failed.
        match self.still_there((chapter, &book), known) {
            Ok(true) => Ok(self.queued((chapter, book), state)),
            Ok(false) => self.give_back(&book, DownloadError::UnknownChapter),
            Err(failure) => self.give_back(&book, failure.into()),
        }
    }

    /// Whether the book is still in the cache: by its chapter when the caller had only the
    /// chapter, by the book itself when the caller named it.
    fn still_there(
        &self,
        (chapter, book): (&ChapterId, &BookId),
        named: Option<&BookId>,
    ) -> Result<bool, StoreFailure> {
        match named {
            Some(_) => self.ports.catalog.knows_book(book),
            None => Ok(self.ports.catalog.book_of(chapter)?.is_some()),
        }
    }

    /// A new record of the user of the session.
    fn queued(&self, (chapter, book): (&ChapterId, BookId), state: State) -> Record {
        let owner = self.ports.records.owner();
        let queued = Record::queued(chapter.clone(), book);
        Record {
            owner,
            state,
            ..queued
        }
    }

    /// Releases the pin of a request that lost its book, and fails it with `cause`.
    fn give_back(&self, book: &BookId, cause: DownloadError) -> Result<Record, DownloadError> {
        let key = pin_key(&self.ports.records.owner());
        let unpinned = self.ports.covers.unpin(book, &key);
        unpinned.map_err(|_| StoreFailure)?;
        Err(cause)
    }

    fn remove(&self, chapter: &ChapterId, current: Option<Record>) -> Result<(), DownloadError> {
        self.ports.records.remove(chapter)?;
        self.sweep_files(chapter);
        current.map_or(Ok(()), |record| release(&self.ports, &record.book))
    }

    /// The files are the chapter's, shared by the records of every owner that has one (#765).
    fn sweep_files(&self, chapter: &ChapterId) {
        let held = self.held_by_anyone(chapter);
        (!held).then(|| self.ports.files.remove_chapter(chapter));
    }

    /// Moves a chapter on an event of the engine and returns the state it is in now.
    ///
    /// A late event for a chapter that was paused or deleted meanwhile is refused
    /// ([`Refused::Illegal`] or [`DownloadError::NoDownload`]); the file transfer ([`crate::Engine`])
    /// tolerates that and drops the work of the chapter.
    ///
    /// # Errors
    /// [`DownloadError::NoDownload`] for a chapter with no record; [`DownloadError::Refused`]
    /// when the event does not follow from the state, or when a chapter is finished while a
    /// file has no length stored (`DOWN-C8`); [`DownloadError::Store`].
    pub fn report(&self, chapter: &ChapterId, reported: Event) -> Result<State, DownloadError> {
        let _writing = self.writing();
        let record = self.record(chapter)?.ok_or(DownloadError::NoDownload)?;
        let state = event(record.state, reported, record.completeness())?;
        self.ports.records.save(&Record { state, ..record })?;
        self.counting.note(chapter, state);
        self.touched();
        Ok(state)
    }

    /// Lists the files of a chapter by their final names, once its manifest is planned. A file
    /// that was listed before keeps its stored length.
    ///
    /// The file transfer must plan a chapter before it reports [`Event::Finished`]: a chapter
    /// finished with no plan is done with zero files, which is right only for a text chapter.
    ///
    /// # Errors
    /// [`DownloadError::NoDownload`] for a chapter with no record;
    /// [`DownloadError::DuplicateFile`] when a name is listed twice; [`DownloadError::Store`].
    pub fn plan(&self, chapter: &ChapterId, names: Vec<FileName>) -> Result<(), DownloadError> {
        let _writing = self.writing();
        let distinct = names.iter().collect::<std::collections::HashSet<_>>();
        (distinct.len() == names.len())
            .then_some(())
            .ok_or(DownloadError::DuplicateFile)?;
        let record = self.record(chapter)?.ok_or(DownloadError::NoDownload)?;
        let files = replanned(&record.files, names);
        self.ports.records.save(&Record { files, ..record })?;
        self.touched();
        Ok(())
    }

    /// Takes over the lengths another owner stored for a chapter just planned, when that record
    /// finished every file the plan names with the size it states (#776): the files on disk are
    /// the chapter's, and fetching them again would write the same names. `sources` come from the
    /// manifest the server gave the owner of this record, so one it refuses never gets here. The
    /// transfer still compares each length with the disk before it keeps a file.
    pub(super) fn adopt(
        &self,
        chapter: &ChapterId,
        sources: &[Source],
    ) -> Result<(), DownloadError> {
        let _writing = self.writing();
        let record = self.record(chapter)?.ok_or(DownloadError::NoDownload)?;
        let everyone = self.ports.records.everyone()?;
        let same = |other: &Record| other.chapter == *chapter && other.finished_all(sources);
        let found = everyone.into_iter().find(same);
        let taken = found.map(|Record { files, .. }| Record { files, ..record });
        let saved = taken.map(|own| self.ports.records.save(&own));
        Ok(saved.unwrap_or(Ok(()))?)
    }

    /// Stores the length of a file that has its final name.
    ///
    /// # Errors
    /// [`DownloadError::NoDownload`] for a chapter with no record;
    /// [`DownloadError::UnknownFile`] for a name the chapter does not list;
    /// [`DownloadError::Store`].
    pub fn complete(&self, chapter: &ChapterId, done: &Finished) -> Result<(), DownloadError> {
        let _writing = self.writing();
        let mut record = self.record(chapter)?.ok_or(DownloadError::NoDownload)?;
        let file = record.files.iter_mut().find(|file| file.name == done.name);
        file.ok_or(DownloadError::UnknownFile)?.length = Some(done.length);
        self.ports.records.save(&record)?;
        self.touched();
        Ok(())
    }

    /// The record of a chapter as it is stored, `None` when it is not downloaded.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn record(&self, chapter: &ChapterId) -> Result<Option<Record>, DownloadError> {
        Ok(self.ports.records.get(chapter)?)
    }

    /// Whether any owner has a record of the chapter; a store that cannot answer says yes, so
    /// that no file is deleted on a guess.
    pub(super) fn held_by_anyone(&self, chapter: &ChapterId) -> bool {
        let everyone = self.ports.records.everyone();
        everyone.map_or(true, |all| has(&all, chapter))
    }

    /// The state of a chapter, `None` when it is not downloaded.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn state(&self, chapter: &ChapterId) -> Result<Option<State>, DownloadError> {
        Ok(self.seen.get(chapter)?.map(|record| record.state))
    }

    /// Every record, in the order the chapters were first queued: the queue the engine runs.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn queue(&self) -> Result<Vec<Record>, DownloadError> {
        Ok(self.ports.records.all()?)
    }

    /// The summary of a book.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn summary(&self, book: &BookId) -> Result<Summary, DownloadError> {
        let records = self.seen.of_book(book)?;
        Ok(Summary::of(records.into_iter().map(|record| record.state)))
    }

    /// What is downloaded on this device (`DOWN-C20`): the chapters done and the bytes of their
    /// files, read from the lengths stored in the records, so a temporary file is not counted.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn totals(&self) -> Result<Totals, DownloadError> {
        Ok(Totals::of(self.seen.all()?))
    }

    /// What is downloaded of one book (`DOWN-C20`).
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn totals_of(&self, book: &BookId) -> Result<Totals, DownloadError> {
        Ok(Totals::of(self.seen.of_book(book)?))
    }

    /// What is downloaded on this device, as a watchable value.
    #[must_use]
    pub fn watch_totals(&self) -> Watch<Totals> {
        let records = self.seen.clone();
        let read: Reader<Totals> = Arc::new(move || Some(Totals::of(records.all().ok()?)));
        Watch::new(self.revision.subscribe(), read)
    }

    /// What is downloaded of one book, as a watchable value.
    #[must_use]
    pub fn watch_book_totals(&self, book: &BookId) -> Watch<Totals> {
        let (records, book) = (self.seen.clone(), book.clone());
        let read: Reader<Totals> = Arc::new(move || Some(Totals::of(records.of_book(&book).ok()?)));
        Watch::new(self.revision.subscribe(), read)
    }

    /// The state of a chapter as a watchable value, with its progress.
    #[must_use]
    pub fn watch_chapter(&self, chapter: &ChapterId) -> Watch<Option<State>> {
        let read = chapter_reader(self.seen.clone(), chapter.clone());
        Watch::new(self.revision.subscribe(), read)
    }

    /// The summary of the whole queue as a watchable value: the counts of every chapter by state
    /// and the progress of the active ones. It is for the notification of a run, and counts the done
    /// ones as they are stored.
    #[must_use]
    pub fn watch_queue(&self) -> Watch<Summary> {
        let records = Arc::clone(&self.ports.records);
        Watch::new(self.revision.subscribe(), queue_reader(records))
    }

    /// Whether the queue has work to run, as a watchable value.
    #[must_use]
    pub fn watch_work(&self) -> Watch<Work> {
        let records = Arc::clone(&self.ports.records);
        Watch::new(self.revision.subscribe(), work_reader(records))
    }

    /// The state of every chapter of a book that has a record, in the order the chapters were
    /// queued.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn chapter_states(&self, book: &BookId) -> Result<Vec<(ChapterId, State)>, DownloadError> {
        Ok(states_of(self.seen.of_book(book)?))
    }

    /// [`Downloads::chapter_states`] as a watchable value: a screen of the chapters of a book
    /// updates one chapter from it without asking for the list again.
    #[must_use]
    pub fn watch_chapter_states(&self, book: &BookId) -> Watch<Vec<(ChapterId, State)>> {
        let (records, book) = (self.seen.clone(), book.clone());
        let read: Reader<Vec<(ChapterId, State)>> =
            Arc::new(move || Some(states_of(records.of_book(&book).ok()?)));
        Watch::new(self.revision.subscribe(), read)
    }

    /// The summary of a book as a watchable value.
    #[must_use]
    pub fn watch_book(&self, book: &BookId) -> Watch<Summary> {
        let read = book_reader(self.seen.clone(), book.clone());
        Watch::new(self.revision.subscribe(), read)
    }
}

fn queue_all(
    downloads: &Downloads,
    book: &BookId,
    chapters: &[ChapterId],
) -> Result<Applied, DownloadError> {
    chapters
        .iter()
        .try_fold(Applied::default(), |done, chapter| {
            queue_one(downloads, (book, chapter)).map(|made| done.with(made))
        })
}

fn queue_one(
    downloads: &Downloads,
    (book, chapter): (&BookId, &ChapterId),
) -> Result<Change, DownloadError> {
    let _writing = downloads.writing();
    let current = downloads.ports.records.get(chapter)?;
    let state = current.as_ref().map(|record| record.state);
    let change = request(state, Request::Download);
    if let Change::Set(next) = change {
        let slot = Slot {
            chapter,
            book: Some(book),
            current,
        };
        downloads.set(slot, next)?;
        downloads.touched();
    }
    Ok(change)
}

impl Applied {
    const fn with(self, change: Change) -> Self {
        match change {
            Change::Keep => self,
            _ => Self {
                changed: self.changed.saturating_add(1),
            },
        }
    }
}

/// Where the paging of a chapter list stands.
#[derive(Debug, Default)]
enum Cursor {
    #[default]
    First,
    After(String),
    End,
}

#[derive(Debug, Default)]
struct Paging {
    chapters: Vec<ChapterId>,
    cursor: Cursor,
}

impl Paging {
    /// The cursor to ask the next page with; `None` for the first page, and when it is read.
    fn cursor(&self) -> Option<&str> {
        match &self.cursor {
            Cursor::After(cursor) => Some(cursor),
            _ => None,
        }
    }

    const fn read(&self) -> bool {
        matches!(self.cursor, Cursor::End)
    }

    /// Takes a page; a cursor that does not move ends the list, or it would page forever.
    fn take(&mut self, page: CatalogPage) {
        let moved = page
            .next
            .filter(|next| self.cursor() != Some(next.as_str()));
        self.chapters.extend(page.chapters);
        self.cursor = moved.map_or(Cursor::End, Cursor::After);
    }
}

/// Every chapter of the book the server lists, page by page.
async fn listed(catalog: &dyn Catalog, book: &BookId) -> Result<Vec<ChapterId>, DownloadError> {
    let mut paging = Paging::default();
    while !paging.read() {
        let page = catalog.page(book, paging.cursor()).await?;
        paging.take(page);
    }
    Ok(paging.chapters)
}

/// The chapters of a book that have a record.
fn recorded(records: &dyn Records, book: &BookId) -> Result<Vec<ChapterId>, DownloadError> {
    let found = records.of_book(book)?;
    Ok(found.into_iter().map(|record| record.chapter).collect())
}

/// Unpins the cover of a book when its last download is gone.
fn release(ports: &Ports, book: &BookId) -> Result<(), DownloadError> {
    if ports.records.of_book(book)?.is_empty() {
        let key = pin_key(&ports.records.owner());
        ports.covers.unpin(book, &key).map_err(|_| StoreFailure)?;
    }
    Ok(())
}

/// The files of a plan, each with the length it had before when it was listed before.
fn replanned(before: &[FileRecord], names: Vec<FileName>) -> Vec<FileRecord> {
    let length = |name: &FileName| {
        let same = before.iter().find(|file| file.name == *name);
        same.and_then(|file| file.length)
    };
    names
        .into_iter()
        .map(|name| FileRecord {
            length: length(&name),
            name,
        })
        .collect()
}

fn chapter_reader(records: Seen, chapter: ChapterId) -> Reader<Option<State>> {
    Arc::new(move || {
        let found = records.get(&chapter).ok()?;
        Some(found.map(|record| record.state))
    })
}

/// Whether a record of the chapter is among `records`.
fn has(records: &[Record], chapter: &ChapterId) -> bool {
    records.iter().any(|record| record.chapter == *chapter)
}

const fn is_active(record: &Record) -> bool {
    matches!(record.state, State::Queued(_) | State::Running(_))
}

fn states_of(records: Vec<Record>) -> Vec<(ChapterId, State)> {
    let state = |record: Record| (record.chapter, record.state);
    records.into_iter().map(state).collect()
}

fn queue_reader(records: Arc<dyn Records>) -> Reader<Summary> {
    Arc::new(move || {
        let all = records.all().ok()?;
        Some(Summary::of(all.into_iter().map(|record| record.state)))
    })
}

fn work_reader(records: Arc<dyn Records>) -> Reader<Work> {
    Arc::new(move || {
        let all = records.all().ok()?;
        Some(Work::of(all.into_iter().map(|record| record.state)))
    })
}

fn book_reader(records: Seen, book: BookId) -> Reader<Summary> {
    Arc::new(move || {
        let found = records.of_book(&book).ok()?;
        Some(Summary::of(found.into_iter().map(|record| record.state)))
    })
}
