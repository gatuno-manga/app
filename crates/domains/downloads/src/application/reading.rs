//! A downloaded chapter as a reading source (`DOWN-C19`, `READ-O1`).
//!
//! Every answer comes from the records, the file metadata and the stored manifest: no network
//! call, so the same with the server reachable or not. Which source the reader prefers is the
//! reader's rule (#473).

use std::sync::Arc;

use gatuno_core::ChapterId;

use crate::application::downloads::Downloads;
use crate::application::seen::Seen;
use crate::application::watch::{Reader, Watch};
use crate::domain::{
    Availability, Damage, DownloadError, Downloaded, DownloadedFile, FileName, FileRecord,
    Integrity, Opened, Record, Snapshot, State, StoredManifests, reconcile,
};
use gatuno_content::Manifest;

/// The read side of the downloads.
#[derive(Debug, Clone)]
pub struct Reading {
    downloads: Arc<Downloads>,
    manifests: Arc<dyn StoredManifests>,
}

impl Reading {
    /// The read side over the downloads object and the stored manifests.
    #[must_use]
    pub fn new(downloads: Arc<Downloads>, manifests: Arc<dyn StoredManifests>) -> Self {
        Self {
            downloads,
            manifests,
        }
    }

    /// Opens a chapter for reading: its manifest and the file of every page or document. What
    /// the chapter holds is what it held when it was downloaded, whatever the server has now.
    ///
    /// Only a done chapter opens. Before it answers it checks from the file metadata, reading no
    /// file, that every file is under its final name with the length the record stores. A file
    /// that is not, or a manifest that is missing or does not fit the files, is
    /// [`Opened::Damaged`], and the record becomes paused as the reconcile of the start would
    /// make it, so the chapter can be resumed.
    ///
    /// # Errors
    /// [`DownloadError::Store`] when the records or the manifests could not be read or written.
    ///
    /// The one blocking mutex of the object is held while the metadata of the files is read:
    /// one `stat` per file, so the hold is short and no other writer sees a half-settled record.
    pub fn open(&self, chapter: &ChapterId) -> Result<Opened, DownloadError> {
        let _writing = self.downloads.writing();
        let found = self.downloads.ports.records.get(chapter)?;
        let done = found.filter(|record| record.state == State::Done);
        done.map_or(Ok(Opened::NotDownloaded), |record| self.check(record))
    }

    /// The files of a done record against the disk, then the manifest against the files.
    fn check(&self, record: Record) -> Result<Opened, DownloadError> {
        let broken = self.downloads.broken(&record);
        match broken.as_slice() {
            [] => self.with_manifest(record),
            _ => self.settle(record, broken),
        }
    }

    fn settle(&self, record: Record, broken: Vec<FileName>) -> Result<Opened, DownloadError> {
        self.downloads.settle_broken(record, &broken)?;
        Ok(Opened::Damaged(Damage::Files(broken)))
    }

    /// The manifests answer for the user of the session at that moment. When that is no longer
    /// the owner of the record (a sign-out, another account), the answer says nothing of the
    /// download, so it is neither opened nor paused.
    fn with_manifest(&self, record: Record) -> Result<Opened, DownloadError> {
        let stored = self.manifests.get(&record.chapter)?;
        let owned = self.downloads.ports.records.owner() == record.owner;
        owned
            .then_some(record)
            .map_or(Ok(Opened::NotDownloaded), |held| self.fitting(held, stored))
    }

    /// Opens the record with what it was made from, when that fits the files, or pauses it.
    fn fitting(&self, record: Record, stored: Option<Manifest>) -> Result<Opened, DownloadError> {
        let count = record.files.len();
        let opened = stored.map(|current| self.with_snapshot(&record, current));
        let opened = opened.transpose()?.flatten();
        match opened.filter(|each| Snapshot::of(each).fits(count)) {
            Some(manifest) => Ok(self.ready(&record, manifest)),
            None => self.unreadable(record),
        }
    }

    /// The stored manifest with what the record was made from, when that is known.
    fn with_snapshot(
        &self,
        record: &Record,
        current: Manifest,
    ) -> Result<Option<Manifest>, DownloadError> {
        let kept = self.snapshot(record, &current)?;
        Ok(kept.map(|each| each.over(current)))
    }

    /// What the record was made from. A download finished before that was kept gets it here, on
    /// its first open, before anything asks the server for the chapter again (#983).
    fn snapshot(
        &self,
        record: &Record,
        stored: &Manifest,
    ) -> Result<Option<Snapshot>, DownloadError> {
        let records = &self.downloads.ports.records;
        let found = records.kept(&record.owner, &record.chapter)?;
        found.map_or_else(|| self.adopted(record, stored), |kept| Ok(Some(kept)))
    }

    fn adopted(
        &self,
        record: &Record,
        stored: &Manifest,
    ) -> Result<Option<Snapshot>, DownloadError> {
        let made = Snapshot::of_files(stored, &record.files);
        let key = (&record.owner, &record.chapter);
        let records = &self.downloads.ports.records;
        made.iter().try_for_each(|each| records.keep(key, each))?;
        Ok(made)
    }

    fn ready(&self, record: &Record, manifest: Manifest) -> Opened {
        let downloaded = Downloaded::new(manifest, self.files_of(record));
        Opened::Ready(Box::new(downloaded))
    }

    fn unreadable(&self, record: Record) -> Result<Opened, DownloadError> {
        self.pause(record)?;
        Ok(Opened::Damaged(Damage::Manifest))
    }

    /// Whether a chapter is downloaded, from its record alone.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn availability(&self, chapter: &ChapterId) -> Result<Availability, DownloadError> {
        let state = self.downloads.state(chapter)?;
        Ok(availability_of(state))
    }

    /// [`Reading::availability`] for a list of chapters, in the order given.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn availability_of(
        &self,
        chapters: &[ChapterId],
    ) -> Result<Vec<(ChapterId, Availability)>, DownloadError> {
        chapters
            .iter()
            .map(|chapter| Ok((chapter.clone(), self.availability(chapter)?)))
            .collect()
    }

    /// Whether a chapter is downloaded, as a watchable value.
    #[must_use]
    pub fn watch(&self, chapter: &ChapterId) -> Watch<Availability> {
        let (records, chapter) = (self.downloads.seen.clone(), chapter.clone());
        let read: Reader<Availability> = Arc::new(move || availability_in(&records, &chapter));
        Watch::new(self.downloads.subscribe(), read)
    }

    fn files_of(&self, record: &Record) -> Vec<DownloadedFile> {
        let one = |file: &FileRecord| self.downloaded(&record.chapter, file);
        record.files.iter().filter_map(one).collect()
    }

    fn downloaded(&self, chapter: &ChapterId, file: &FileRecord) -> Option<DownloadedFile> {
        let path = self.downloads.ports.files.path(chapter, &file.name);
        let length = file.length?;
        Some(DownloadedFile::new(file.name.clone(), path, length))
    }

    fn pause(&self, record: Record) -> Result<(), DownloadError> {
        let state = reconcile(record.state, Integrity::Broken);
        self.downloads
            .ports
            .records
            .save(&Record { state, ..record })?;
        self.downloads.touched();
        Ok(())
    }
}

const fn availability_of(state: Option<State>) -> Availability {
    match state {
        Some(State::Done) => Availability::Downloaded,
        _ => Availability::NotDownloaded,
    }
}

fn availability_in(records: &Seen, chapter: &ChapterId) -> Option<Availability> {
    let found = records.get(chapter).ok()?;
    Some(availability_of(found.map(|record| record.state)))
}
