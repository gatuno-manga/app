//! The records as a reader sees them (`DOWN-C21`, #852).
//!
//! Until the files were checked against the records in this process, a done record is only what an
//! earlier process left: every read of one looks at the metadata of its files, and one that lost a
//! file reads as paused, which is what the check is about to store. So no reader waits for the check
//! of thousands of files, and none is shown a chapter as done that is not. After the check a read is
//! of the record alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gatuno_core::{BookId, ChapterId};

use crate::domain::{
    FileName, FileRecord, Files, Integrity, Owner, Record, Records, State, StoreFailure, reconcile,
};

/// The records, for whoever shows them.
#[derive(Debug, Clone)]
pub(super) struct Seen {
    records: Arc<dyn Records>,
    files: Arc<dyn Files>,
    checked: Arc<AtomicBool>,
}

impl Seen {
    /// The records over the disk, not checked yet.
    pub(super) fn new(records: Arc<dyn Records>, files: Arc<dyn Files>) -> Self {
        Self {
            records,
            files,
            checked: Arc::default(),
        }
    }

    /// Every record was checked against the disk.
    pub(super) fn trust(&self) {
        self.checked.store(true, Ordering::SeqCst);
    }

    pub(super) fn get(&self, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        Ok(self.records.get(chapter)?.map(|record| self.of(record)))
    }

    pub(super) fn get_of(
        &self,
        owner: &Owner,
        chapter: &ChapterId,
    ) -> Result<Option<Record>, StoreFailure> {
        let found = self.records.get_of(owner, chapter)?;
        Ok(found.map(|record| self.of(record)))
    }

    pub(super) fn of_book(&self, book: &BookId) -> Result<Vec<Record>, StoreFailure> {
        Ok(self.each(self.records.of_book(book)?))
    }

    pub(super) fn all(&self) -> Result<Vec<Record>, StoreFailure> {
        Ok(self.each(self.records.all()?))
    }

    fn each(&self, records: Vec<Record>) -> Vec<Record> {
        records.into_iter().map(|record| self.of(record)).collect()
    }

    fn of(&self, record: Record) -> Record {
        let lost = match (record.state, self.checked.load(Ordering::SeqCst)) {
            (State::Done, false) => broken(&*self.files, &record),
            _ => return record,
        };
        repaired(record, &lost)
    }
}

/// The files of a done record that are not on disk with their stored length. Only a done record is
/// checked: the others have no complete file to lose.
pub(super) fn broken(files: &dyn Files, record: &Record) -> Vec<FileName> {
    let length = |file: &FileRecord| files.length(&record.chapter, &file.name);
    let listed = record.files.iter().filter(|_| record.state == State::Done);
    listed
        .filter(|file| file.length.is_none() || length(file) != file.length)
        .map(|file| file.name.clone())
        .collect()
}

/// The record as the rule of the start leaves it. The files that are broken lose their stored length,
/// so that planning again cannot take them for complete.
pub(super) fn repaired(record: Record, broken: &[FileName]) -> Record {
    let files = if broken.is_empty() {
        Integrity::Intact
    } else {
        Integrity::Broken
    };
    Record {
        state: reconcile(record.state, files),
        files: forgotten(record.files, broken),
        ..record
    }
}

fn forgotten(files: Vec<FileRecord>, broken: &[FileName]) -> Vec<FileRecord> {
    let forget = |file: FileRecord| FileRecord {
        length: file.length.filter(|_| !broken.contains(&file.name)),
        ..file
    };
    files.into_iter().map(forget).collect()
}
