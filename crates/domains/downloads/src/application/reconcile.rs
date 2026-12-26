//! The reconcile of the start (`DOWN-O4`, `DOWN-C21`).

use gatuno_core::ChapterId;

use crate::application::downloads::{Downloads, LEGACY_PIN, pin_key};
use crate::application::seen::{broken, repaired};
use crate::domain::{DownloadError, FileName, Place, Record, Records, State, StoreFailure};

/// How many done records the check of the files reads at a time.
const PAGE: u32 = 50;

/// What the reconcile changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reconciled {
    /// Done records with a missing or short file, now paused.
    pub paused: u32,
    /// Active records, now queued to be planned again.
    pub planned_again: u32,
}

/// What the reconcile did to one record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    Paused,
    PlannedAgain,
    Untouched,
}

const fn effect(before: State, after: State) -> Effect {
    match (before, after) {
        (State::Done, State::Paused) => Effect::Paused,
        (State::Queued(_) | State::Running(_), _) => Effect::PlannedAgain,
        _ => Effect::Untouched,
    }
}

impl Reconciled {
    const fn with(self, effect: Effect) -> Self {
        match effect {
            Effect::Paused => Self {
                paused: self.paused.saturating_add(1),
                ..self
            },
            Effect::PlannedAgain => Self {
                planned_again: self.planned_again.saturating_add(1),
                ..self
            },
            Effect::Untouched => self,
        }
    }
}

impl Downloads {
    /// Reconciles every record with the files on disk, at start, before the queue runs.
    ///
    /// A done record with a file that is missing, or whose length on disk differs from the
    /// length in the record, becomes paused; a running record, whose work died with the process, is
    /// queued to be planned again. Paused, failed and held records stay. Only the metadata of the
    /// files is read.
    ///
    /// Before it compares anything it deletes the temporary files a stopped transfer left, but the
    /// bytes a chapter that is not done can go on from (#897), and the directory of every chapter no
    /// record names. It
    /// reads the records of every owner (#761): the files of another user's queue are theirs, not
    /// left over, and a record that died with the process is queued again whoever owns it.
    ///
    /// # Errors
    /// [`DownloadError::Store`] when the records could not be read or written.
    pub fn reconcile(&self) -> Result<Reconciled, DownloadError> {
        let _writing = self.writing();
        let records = self.ports.records.everyone()?;
        self.ports.files.remove_temporaries(&unfinished(&records));
        let listed: Vec<_> = records
            .iter()
            .map(|record| record.chapter.clone())
            .collect();
        self.ports.files.remove_unlisted(&listed);
        self.repin(&records)?;
        let fold = |sum: Reconciled, record| self.settled(record).map(|done| sum.with(done));
        let summary = records.into_iter().try_fold(Reconciled::default(), fold)?;
        self.seen.trust();
        self.touched();
        Ok(summary)
    }

    /// Checks the files of every done record of every owner at each start, whether or not the queue
    /// has work to run (`DOWN-C21`, #852), and answers how many lost a file: they are paused.
    ///
    /// It is for a thread that may block, and may run beside a run of the queue and any command: it
    /// reads the records in pages and the metadata of the files with no lock held, deletes nothing,
    /// and takes the lock of the writers only to look again at a record that seemed broken. Until it
    /// is over every read of a done record checks its own files (`seen.rs`), so that no reader has
    /// to wait for it.
    ///
    /// # Errors
    /// [`DownloadError::Store`] when the records could not be read or written; the reads go on
    /// checking their own files then.
    pub fn check_files(&self) -> Result<u32, DownloadError> {
        let lost = check_all(self)?;
        self.seen.trust();
        let changed = (lost > 0).then(|| self.touched());
        changed.into_iter().for_each(drop);
        Ok(lost)
    }

    /// Whether the files of a record that was read with no lock are lost, and pauses it when so. It
    /// is read again under the lock: it may have been deleted, or downloaded again, since.
    fn lose(&self, place: Place) -> Result<bool, StoreFailure> {
        let _writing = self.writing();
        let found = self.ports.records.done_from(place, 1)?;
        let same = found.into_iter().find(|(found_at, _)| *found_at == place);
        let paused = same.map(|(_, record)| self.settled(record)).transpose()?;
        Ok(paused == Some(Effect::Paused))
    }

    /// Pins the cover of every book that has a record, with the key of the owner of the record; a
    /// pin is idempotent, so one that a crash lost between the pin and the write of the record is
    /// made again. The one key of the releases before #766 goes for every book that has a
    /// record, once it has its own: kept, it would hold the covers of books nobody downloads any
    /// more. A book with no record keeps the old pin, since the pin port cannot list the books of
    /// a key.
    fn repin(&self, records: &[Record]) -> Result<(), StoreFailure> {
        let covers = &self.ports.covers;
        let pin = |record: &Record| covers.pin(&record.book, &pin_key(&record.owner));
        records
            .iter()
            .try_for_each(|record| pin(record).map_err(|_| StoreFailure))?;
        let release = |record: &Record| covers.unpin(&record.book, LEGACY_PIN);
        records
            .iter()
            .try_for_each(|record| release(record).map_err(|_| StoreFailure))
    }

    /// Pauses a done record whose files `broken` names, as the reconcile of the start does, when
    /// a reader finds them gone.
    pub(super) fn settle_broken(
        &self,
        record: Record,
        broken: &[FileName],
    ) -> Result<(), StoreFailure> {
        settle(&*self.ports.records, record, broken)?;
        self.touched();
        Ok(())
    }

    fn settled(&self, record: Record) -> Result<Effect, StoreFailure> {
        let broken = self.broken(&record);
        settle(&*self.ports.records, record, &broken)
    }

    /// [`broken`] over the files of the disk.
    pub(super) fn broken(&self, record: &Record) -> Vec<FileName> {
        broken(&*self.ports.files, record)
    }
}

/// The chapters some owner has not done: what was saved of a file of theirs is still wanted.
fn unfinished(records: &[Record]) -> Vec<ChapterId> {
    let waiting = records.iter().filter(|each| each.state != State::Done);
    waiting.map(|record| record.chapter.clone()).collect()
}

/// Every done record, page by page: how many were paused.
fn check_all(downloads: &Downloads) -> Result<u32, StoreFailure> {
    let (mut lost, mut next) = (0_u32, Some(Place::default()));
    while let Some(place) = next {
        let page = downloads.ports.records.done_from(place, PAGE)?;
        next = page.last().map(|(last, _)| last.next());
        lost = lost.saturating_add(check_page(downloads, &page)?);
    }
    Ok(lost)
}

fn check_page(downloads: &Downloads, page: &[(Place, Record)]) -> Result<u32, StoreFailure> {
    let suspect = |each: &&(Place, Record)| !downloads.broken(&each.1).is_empty();
    page.iter().filter(suspect).try_fold(0_u32, |sum, each| {
        let lost = downloads.lose(each.0)?;
        Ok(sum.saturating_add(u32::from(lost)))
    })
}

/// Stores the record as the rule leaves it, when that is not how it is.
fn settle(
    records: &dyn Records,
    record: Record,
    broken: &[FileName],
) -> Result<Effect, StoreFailure> {
    let before = record.state;
    let after = repaired(record, broken);
    if before == after.state {
        return Ok(Effect::Untouched);
    }
    records.save(&after)?;
    Ok(effect(before, after.state))
}
