//! The downloads object: the queue of chapters, as the book details, the settings and the
//! reader see it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::CoverKeeper;
use gatuno_core::{BookId, ChapterId};
use tokio::sync::watch;

use crate::application::ended::{Counting, Ended};
use crate::application::intent::{Intent, Intents, Wish};
use crate::application::pauses::Pauses;
use crate::application::seen::Seen;
use crate::application::unsaved::Unsaved;
use crate::application::watch::{Reader, Watch};
use crate::domain::{
    Catalog, CatalogPage, Change, DownloadError, Event, FileName, FileRecord, Files, Finished,
    Holder, Listed, Owner, Readiness, Record, Records, Request, Selection, Snapshot, Source, State,
    StoreFailure, Summary, Totals, Work, apart, event, folder_of, of_language, request,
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
    /// Who asked: the owner of the record, whoever the session has by now.
    owner: &'chapter Owner,
    current: Option<Record>,
}

/// A request over chapters: what is asked, as whom, and whether it still holds.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'request> {
    /// What is asked.
    pub asked: Request,
    /// The owner of the records it reads and writes.
    pub owner: &'request Owner,
    /// The intent it was noted with.
    pub intent: &'request Intent,
}

/// What a request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Applied {
    /// How many chapters changed state or were created or removed; the chapters the request
    /// did not apply to are not counted.
    pub changed: u32,
}

/// What [`Downloads::queue_for`] did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueuedFor {
    /// The chapters it queued.
    pub queued: Vec<ChapterId>,
    /// The chapters it did not get to: the book was paused or deleted, or the notification was
    /// cancelled, since the intent.
    pub left: Vec<ChapterId>,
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
    /// What was asked to be queued and is not yet (#464).
    pub(super) intents: Intents,
    /// The chapters whose host could not be reached (#864); a delete ends the pause of its chapter.
    pub(super) pauses: Pauses,
    /// The chapters whose state the store refused to save (#997).
    pub(super) unsaved: Unsaved,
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
            intents: Intents::default(),
            pauses: Pauses::default(),
            unsaved: Unsaved::default(),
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
    /// loaded or not, by paging the chapter list of `content` (`DOWN-C3`), but those the server has
    /// not ready, which have nothing to download yet (`DOWN-C9`). A pause or a delete of the book
    /// that is asked for meanwhile stops it, and a chapter deleted meanwhile is not queued.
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
        let owner = self.ports.records.owner();
        let intent = self.begin((asked, selection), None);
        intent.after_stops().await;
        let chapters = self.chapters_of(asked, selection).await?;
        let asking = Asking {
            asked,
            owner: &owner,
            intent: &intent,
        };
        chapters
            .iter()
            .try_fold(Applied::default(), self.step(&asking))
    }

    /// Queues the chapters of a book the caller names, for the check of new chapters (`DOWN-C15`):
    /// their own rows may not be in the cache of `content` yet, so the book is given and must be
    /// there. A chapter that has a record is left as it is, and so is one that `intent`, noted when the
    /// check began, does not want any more (#864).
    ///
    /// # Errors
    /// [`DownloadError::UnknownChapter`] when the book is not in the cache;
    /// [`DownloadError::Store`] otherwise. The chapters before the one that failed are queued.
    pub fn queue_for(
        &self,
        (book, chapters): (&BookId, &[ChapterId]),
        intent: &Intent,
    ) -> Result<QueuedFor, DownloadError> {
        queue_all(self, (book, chapters), intent)
    }

    /// Removes the records of chapters the check queued, with their files, when its ledger write
    /// found the book turned off meanwhile.
    pub(super) fn discard(&self, chapters: &[ChapterId]) -> Result<(), DownloadError> {
        let owner = self.ports.records.owner();
        let asking = Asking {
            asked: Request::Delete,
            owner: &owner,
            intent: &Intent::unmarked(),
        };
        chapters
            .iter()
            .try_for_each(|chapter| self.apply_one(&asking, chapter).map(drop))
    }

    /// Pauses every chapter that is queued or running: what cancelling the notification does
    /// (`DOWN-C10`). The files a chapter finished stay. What was asked to be queued and is not yet,
    /// such as a whole book whose list is being read, is not queued any more.
    ///
    /// # Errors
    /// As [`Downloads::apply`].
    pub async fn pause_active(&self) -> Result<Applied, DownloadError> {
        self.intents.stop_all();
        let chapters = self.active()?;
        self.apply(Request::Pause, &Selection::Chapters(chapters))
            .await
    }

    /// The chapters queued, held or running, after the write under way, if any.
    fn active(&self) -> Result<Vec<ChapterId>, DownloadError> {
        let _writing = self.writing();
        let active = self.queue()?.into_iter().filter(Record::is_active);
        Ok(active.map(|record| record.chapter).collect())
    }

    /// Applies the request to one more chapter and counts it when it did something.
    fn step<'request>(
        &'request self,
        asking: &'request Asking<'_>,
    ) -> impl Fn(Applied, &ChapterId) -> Result<Applied, DownloadError> + 'request {
        move |done, chapter| self.apply_one(asking, chapter).map(|made| done.with(made))
    }

    async fn chapters_of(
        &self,
        asked: Request,
        selection: &Selection,
    ) -> Result<Vec<ChapterId>, DownloadError> {
        match (selection, asked) {
            (Selection::Chapters(chapters), _) => Ok(chapters.clone()),
            (Selection::Book(book), Request::Download) => Ok(ready(self.listed(book).await?)),
            (Selection::Book(book), _) => self.recorded(book),
            (one, _) => self.in_one(asked, one.one_language()).await,
        }
    }

    /// What `asked` is about of `language` of `book`: for a download the ready chapters the
    /// server lists, else those that have a record.
    async fn in_one(
        &self,
        asked: Request,
        named: Option<(&BookId, &str)>,
    ) -> Result<Vec<ChapterId>, DownloadError> {
        // The other selections are taken above.
        let (book, language) = named.ok_or(DownloadError::UnknownChapter)?;
        let wanted = |listed| ready(of_language(listed, Some(language)));
        match asked {
            Request::Download => self.listed(book).await.map(wanted),
            _ => self.recorded_in(book, language),
        }
    }

    fn apply_one(&self, asking: &Asking<'_>, chapter: &ChapterId) -> Result<Change, DownloadError> {
        let change = self.change_one(asking, chapter)?;
        match change {
            Change::Keep => (),
            _ => self.touched(),
        }
        Ok(change)
    }

    /// Whether the language of `chapter` was paused since `intent` was noted (#1044).
    fn is_held_back(&self, intent: &Intent, chapter: &ChapterId) -> Result<bool, DownloadError> {
        let paused = intent.paused_languages();
        // Nothing is looked up for an intent that no pause of a language reached.
        let found = (!paused.is_empty()).then(|| self.ports.catalog.language_of(chapter));
        let language = found.transpose()?.flatten();
        Ok(language.is_some_and(|each| paused.contains(&each)))
    }

    /// Applies the request to one chapter and tells no watcher.
    pub(super) fn change_one(
        &self,
        asking: &Asking<'_>,
        chapter: &ChapterId,
    ) -> Result<Change, DownloadError> {
        let _writing = self.writing();
        // What the user acts on is what was shown: a chapter that lost a file resumes, also before
        // the check of the start got to it (#852).
        let current = self.seen.get_of(asking.owner, chapter)?;
        // Under the lock of the writers: after a delete or a pause marked it, nothing is written.
        let state = current.as_ref().map(|record| record.state);
        let held_back = self.is_held_back(asking.intent, chapter)?;
        let wanted = (asking.intent.wants(chapter) && !held_back).then_some(asking.asked);
        let change = wanted.map_or(Change::Keep, |asked| request(state, asked));
        match change {
            Change::Set(state) => self.set(
                Slot {
                    chapter,
                    book: None,
                    owner: asking.owner,
                    current,
                },
                state,
            )?,
            Change::Remove => self.remove((asking.owner, chapter), current)?,
            Change::Keep => (),
        }
        Ok(change)
    }

    fn set(&self, slot: Slot<'_>, state: State) -> Result<(), DownloadError> {
        self.forget_counts();
        let created = slot.current.is_none();
        let record = match slot.current {
            Some(record) => Record { state, ..record },
            None => self.fresh(&slot, state)?,
        };
        let saved = self.ports.records.save(&record);
        // A record that was not written leaves no download, so the pin `fresh` took goes back.
        let undo = saved.is_err() && created;
        undo.then(|| release(&self.ports, &record.owner, &record.book))
            .into_iter()
            .for_each(drop);
        saved?;
        // What the user asks for starts at once.
        self.unsaved
            .forget(&(record.owner.clone(), record.chapter.clone()));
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
        self.ports.records.is_active().unwrap_or(true)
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
    fn fresh(&self, slot: &Slot<'_>, state: State) -> Result<Record, DownloadError> {
        let (chapter, known) = (slot.chapter, slot.book);
        let book = match known {
            Some(given) => given.clone(),
            None => self
                .ports
                .catalog
                .book_of(chapter)?
                .ok_or(DownloadError::UnknownChapter)?,
        };
        self.ports
            .covers
            .pin(&book, &pin_key(slot.owner))
            .map_err(|_| StoreFailure)?;
        // A sign-out or a change of user wipes the books and the covers without this lock. If it
        // ran between the lookup and the pin, the pin landed on a book that is gone and a record
        // would point at a chapter `content` no longer has: look again, and give the pin back,
        // whether the second look found nothing or failed.
        match self.still_there((chapter, &book), known) {
            Ok(true) => Ok(Record {
                owner: slot.owner.clone(),
                state,
                ..Record::queued(chapter.clone(), book)
            }),
            Ok(false) => self.give_back((slot.owner, &book), DownloadError::UnknownChapter),
            Err(failure) => self.give_back((slot.owner, &book), failure.into()),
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

    /// Releases the pin of a request that lost its book, and fails it with `cause`.
    fn give_back(
        &self,
        (owner, book): (&Owner, &BookId),
        cause: DownloadError,
    ) -> Result<Record, DownloadError> {
        let unpinned = self.ports.covers.unpin(book, &pin_key(owner));
        unpinned.map_err(|_| StoreFailure)?;
        Err(cause)
    }

    fn remove(
        &self,
        (owner, chapter): (&Owner, &ChapterId),
        current: Option<Record>,
    ) -> Result<(), DownloadError> {
        self.ports.records.remove_of(owner, chapter)?;
        self.pauses.forget(&(owner.clone(), chapter.clone()));
        self.sweep_files(chapter);
        sweep_unnamed(&self.ports, chapter, Keeping::Finished);
        current.map_or(Ok(()), |record| release(&self.ports, owner, &record.book))
    }

    /// The files are the chapter's, shared by the records of every owner that has one (#765).
    fn sweep_files(&self, chapter: &ChapterId) {
        let held = self.held_by_anyone(chapter);
        (!held).then(|| self.ports.files.remove_chapter(chapter));
    }

    /// Removes the files of a chapter no owner has a record of, for a transfer that ends after the
    /// delete. Under the lock of the writers, so that the files of one queued again are not taken.
    pub(super) fn sweep_deleted(&self, chapter: &ChapterId) {
        let _writing = self.writing();
        self.sweep_files(chapter);
        sweep_unnamed(&self.ports, chapter, self.keeping_after(chapter));
    }

    /// With a record of the session's user, a transfer of it may be naming a file; with none, the
    /// transfer that ended was of a deleted download. A store that cannot answer keeps more.
    fn keeping_after(&self, chapter: &ChapterId) -> Keeping {
        match self.ports.records.get(chapter) {
            Ok(None) => Keeping::Finished,
            _ => Keeping::Planned,
        }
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
        sweep_unnamed(&self.ports, chapter, Keeping::Finished);
        self.touched();
        Ok(())
    }

    /// The plan with names that overwrite no finished file another owner's record has of another
    /// version of the chapter (#983).
    ///
    /// The record of the session's user loses the length of each file the plan replaces, so that
    /// it is fetched again (#951). This comes before the snapshot of the plan is kept: a finished
    /// file is then always one of the snapshot on its record, also after a stop in between.
    pub(super) fn place(
        &self,
        chapter: &ChapterId,
        sources: Vec<Source>,
    ) -> Result<Vec<Source>, DownloadError> {
        let _writing = self.writing();
        let own = self.ports.records.owner();
        let holders = self.ports.records.holders(chapter)?.into_iter();
        let (mine, others): (Vec<_>, Vec<_>) = holders.partition(|record| record.owner == own);
        let folder = mine.first().map_or(1, |record| folder_of(&record.files));
        let others = others.into_iter().map(|record| self.holder(record));
        let others = others.collect::<Result<Vec<_>, _>>()?;
        let placed = apart(sources, folder, &others);
        mine.into_iter()
            .try_for_each(|record| self.forget_replaced(record, &placed))?;
        Ok(placed)
    }

    /// Forgets the length of each file of `record` that `placed` has another file for.
    fn forget_replaced(&self, record: Record, placed: &[Source]) -> Result<(), StoreFailure> {
        let holder = self.holder(record.clone())?;
        let files = holder.unreplaced(placed);
        let changed = files != record.files;
        let saved = changed.then(|| self.ports.records.save(&Record { files, ..record }));
        saved.unwrap_or(Ok(()))
    }

    fn holder(&self, record: Record) -> Result<Holder, StoreFailure> {
        let snapshot = self.ports.records.kept(&record.owner, &record.chapter)?;
        Ok(Holder {
            files: record.files,
            snapshot,
        })
    }

    /// Keeps what the planned files of a chapter are made from, for the reader (#983).
    pub(super) fn keep(
        &self,
        chapter: &ChapterId,
        snapshot: &Snapshot,
    ) -> Result<(), DownloadError> {
        let _writing = self.writing();
        let owner = self.ports.records.owner();
        Ok(self.ports.records.keep((&owner, chapter), snapshot)?)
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
        self.ports.records.is_held(chapter).unwrap_or(true)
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
    (book, chapters): (&BookId, &[ChapterId]),
    intent: &Intent,
) -> Result<QueuedFor, DownloadError> {
    let owner = downloads.ports.records.owner();
    let asking = Asking {
        asked: Request::Download,
        owner: &owner,
        intent,
    };
    chapters
        .iter()
        .try_fold(QueuedFor::default(), |done, chapter| {
            let made = queue_one(downloads, &asking, (book, chapter))?;
            Ok(done.with(chapter, made))
        })
}

fn queue_one(
    downloads: &Downloads,
    asking: &Asking<'_>,
    (book, chapter): (&BookId, &ChapterId),
) -> Result<Made, DownloadError> {
    let _writing = downloads.writing();
    let current = downloads.ports.records.get_of(asking.owner, chapter)?;
    let state = current.as_ref().map(|record| record.state);
    // Under the lock of the writers, as in `change_one`.
    // Left as one of a paused book is: new, so that a later check queues it.
    if downloads.is_held_back(asking.intent, chapter)? {
        return Ok(Made::Left);
    }
    match (asking.intent.wish(chapter), request(state, asking.asked)) {
        (Wish::Stopped, _) => Ok(Made::Left),
        (Wish::Wanted, Change::Set(next)) => {
            let slot = Slot {
                chapter,
                book: Some(book),
                owner: asking.owner,
                current,
            };
            downloads.set(slot, next)?;
            downloads.touched();
            Ok(Made::Queued)
        }
        _ => Ok(Made::Nothing),
    }
}

/// What the check did with a chapter.
#[derive(Debug, Clone, Copy)]
enum Made {
    Queued,
    /// The check was stopped before it.
    Left,
    /// It has a download, or was deleted meanwhile.
    Nothing,
}

impl QueuedFor {
    fn with(mut self, chapter: &ChapterId, made: Made) -> Self {
        match made {
            Made::Queued => self.queued.push(chapter.clone()),
            Made::Left => self.left.push(chapter.clone()),
            Made::Nothing => (),
        }
        self
    }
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
    chapters: Vec<Listed>,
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
pub(super) async fn listed(
    catalog: &dyn Catalog,
    book: &BookId,
) -> Result<Vec<Listed>, DownloadError> {
    let mut paging = Paging::default();
    while !paging.read() {
        let page = catalog.page(book, paging.cursor()).await?;
        paging.take(page);
    }
    Ok(paging.chapters)
}

/// The chapters of a list that can be downloaded.
pub(super) fn ready(listed: Vec<Listed>) -> Vec<ChapterId> {
    let ready = listed
        .into_iter()
        .filter(|each| each.readiness == Readiness::Ready);
    ready.map(|each| each.chapter).collect()
}

/// Which names of the records of a chapter keep a file.
#[derive(Debug, Clone, Copy)]
enum Keeping {
    /// Those with a length: a name with none keeps nothing, since its bytes are fetched again
    /// before they are read. Only with no transfer of the chapter that may have just named a file.
    Finished,
    /// Every planned one: a transfer renames a file before its length is stored.
    Planned,
}

/// Removes the files of a chapter that no record of it keeps, while one still holds it: those of
/// a version only a removed or a planned again record had (#983). With no record at all,
/// [`Downloads::sweep_files`] removes the directory.
fn sweep_unnamed(ports: &Ports, chapter: &ChapterId, keeping: Keeping) {
    // A store that cannot answer names every file: nothing is deleted on a guess.
    let holders = ports.records.holders(chapter);
    let holders = holders.ok().filter(|found| !found.is_empty());
    let found = || ports.files.names(chapter);
    let unnamed = holders.map(|holders| unnamed(found(), (&holders, keeping)));
    for name in unnamed.into_iter().flatten() {
        ports.files.remove_file(chapter, &name);
    }
}

/// The names of `found` that none of `holders` keeps.
fn unnamed(found: Vec<FileName>, (holders, keeping): (&[Record], Keeping)) -> Vec<FileName> {
    let files = holders.iter().flat_map(|record| &record.files);
    let kept = files.filter(|file| matches!(keeping, Keeping::Planned) || file.length.is_some());
    let named: std::collections::HashSet<_> = kept.map(|file| &file.name).collect();
    let found = found.into_iter();
    found.filter(|name| !named.contains(name)).collect()
}

/// Unpins the cover of a book when its last download is gone.
fn release(ports: &Ports, owner: &Owner, book: &BookId) -> Result<(), DownloadError> {
    if !ports.records.has_book(owner, book)? {
        let key = pin_key(owner);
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
