//! The reconcile of the start (`DOWN-O4`, `DOWN-C21`).

use crate::application::downloads::Downloads;
use crate::domain::{
    DownloadError, FileRecord, Integrity, Record, Records, State, StoreFailure, reconcile,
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
    /// metadata of the files is read. The temporary files of the download directory are deleted
    /// before this runs, by the file transfer.
    ///
    /// # Errors
    /// [`DownloadError::Store`] when the records could not be read or written.
    pub fn reconcile(&self) -> Result<Reconciled, DownloadError> {
        let _writing = self.writing();
        let records = self.ports.records.all()?;
        let fold = |sum: Reconciled, record| self.settled(record).map(|done| sum.with(done));
        let summary = records.into_iter().try_fold(Reconciled::default(), fold)?;
        self.touched();
        Ok(summary)
    }

    fn settled(&self, record: Record) -> Result<Effect, StoreFailure> {
        let files = self.integrity(&record);
        settle(&*self.ports.records, record, files)
    }

    /// Whether every file of a done record is on disk with the stored length. Only a done
    /// record is checked: the others have no complete file to lose.
    pub(super) fn integrity(&self, record: &Record) -> Integrity {
        let broken = self.broken(record);
        broken.map_or(Integrity::Intact, |_| Integrity::Broken)
    }

    /// The first file of a done record that is not on disk with its stored length.
    fn broken<'record>(&self, record: &'record Record) -> Option<&'record FileRecord> {
        let length = |file: &FileRecord| self.ports.files.length(&record.chapter, &file.name);
        let files = record.files.iter().filter(|_| record.state == State::Done);
        files
            .into_iter()
            .find(|file| file.length.is_none() || length(file) != file.length)
    }
}

/// Stores the state the rule gives a record, when it is not the one it has.
fn settle(records: &dyn Records, record: Record, files: Integrity) -> Result<Effect, StoreFailure> {
    let (before, after) = (record.state, reconcile(record.state, files));
    if before == after {
        return Ok(Effect::Untouched);
    }
    records.save(&Record {
        state: after,
        ..record
    })?;
    Ok(effect(before, after))
}
