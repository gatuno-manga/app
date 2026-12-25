//! The reconcile of the start (`DOWN-O4`, `DOWN-C21`).

use crate::application::downloads::{Downloads, LEGACY_PIN, pin_key};
use crate::domain::{
    DownloadError, FileName, FileRecord, Integrity, Record, Records, State, StoreFailure, reconcile,
};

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
    /// length in the record, becomes paused; a queued or running record, whose work died with
    /// the process, is queued to be planned again. Paused and failed records stay. Only the
    /// metadata of the files is read.
    ///
    /// Before it compares anything it deletes every temporary file of the download directory,
    /// which a stopped transfer left, and the directory of every chapter no record names. It
    /// reads the records of every owner (#761): the files of another user's queue are theirs, not
    /// left over, and a record that died with the process is queued again whoever owns it.
    ///
    /// # Errors
    /// [`DownloadError::Store`] when the records could not be read or written.
    pub fn reconcile(&self) -> Result<Reconciled, DownloadError> {
        let _writing = self.writing();
        self.ports.files.remove_temporaries();
        let records = self.ports.records.everyone()?;
        let listed: Vec<_> = records
            .iter()
            .map(|record| record.chapter.clone())
            .collect();
        self.ports.files.remove_unlisted(&listed);
        self.repin(&records)?;
        let fold = |sum: Reconciled, record| self.settled(record).map(|done| sum.with(done));
        let summary = records.into_iter().try_fold(Reconciled::default(), fold)?;
        self.touched();
        Ok(summary)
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

    /// The files of a done record that are not on disk with their stored length. Only a done
    /// record is checked: the others have no complete file to lose.
    pub(super) fn broken(&self, record: &Record) -> Vec<FileName> {
        let length = |file: &FileRecord| self.ports.files.length(&record.chapter, &file.name);
        let files = record.files.iter().filter(|_| record.state == State::Done);
        files
            .filter(|file| file.length.is_none() || length(file) != file.length)
            .map(|file| file.name.clone())
            .collect()
    }
}

/// Stores the state the rule gives a record, when it is not the one it has. The files that are
/// broken lose their stored length, so that planning again cannot take them for complete.
fn settle(
    records: &dyn Records,
    record: Record,
    broken: &[FileName],
) -> Result<Effect, StoreFailure> {
    let files = if broken.is_empty() {
        Integrity::Intact
    } else {
        Integrity::Broken
    };
    let (before, after) = (record.state, reconcile(record.state, files));
    if before == after {
        return Ok(Effect::Untouched);
    }
    records.save(&Record {
        state: after,
        files: forgotten(record.files, broken),
        ..record
    })?;
    Ok(effect(before, after))
}

fn forgotten(files: Vec<FileRecord>, broken: &[FileName]) -> Vec<FileRecord> {
    let forget = |file: FileRecord| FileRecord {
        length: file.length.filter(|_| !broken.contains(&file.name)),
        ..file
    };
    files.into_iter().map(forget).collect()
}
