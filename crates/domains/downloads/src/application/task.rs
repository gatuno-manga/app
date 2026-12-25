//! The work of one chapter: its plan, then its files one after the other, then its end.
//!
//! The lints of the workspace allow one block in a function and none in a method, so the loops
//! and the branches are free functions over a [`Task`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gatuno_core::{ChapterId, RequestScope};

use crate::application::downloads::Downloads;
use crate::application::engine::Shared;
use crate::application::pauses::Paused;
use crate::domain::{
    Body, ByteCount, DownloadError, Event, Failure, FetchFailure, FileName, FileRecord, Finished,
    Incoming, Limits, Link, Owner, Partial, PlanFailure, Progress, Source, Verdict, Waiting,
    WriteFailure, has_room, is_complete, needed,
};

/// Why the work of a chapter stops before its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    /// The chapter fails with a reason.
    Failed(Failure),
    /// The server, or the host of a file, cannot be reached: the chapter waits for it.
    Offline,
    /// The rule of the book type no longer allows the next file (`DOWN-G4`): the chapter waits
    /// for the unmetered network, with the files it finished kept.
    Held,
    /// Nobody wants the work any more: the chapter was paused or deleted, or the session is over.
    Dropped,
}

/// How one try of a file ended, when it did not give the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Try {
    /// Another try may succeed; the failure is what the chapter gets if none does.
    Again(FetchFailure),
    /// No other try is made.
    Final(Stop),
}

const FULL: Try = Try::Final(Stop::Failed(Failure::StorageFull));

const fn fatal(failure: FetchFailure) -> Try {
    Try::Final(Stop::Failed(failure.failure()))
}

impl Try {
    const fn of(failure: FetchFailure) -> Self {
        match failure {
            FetchFailure::Offline => Self::Final(Stop::Offline),
            FetchFailure::NotFound | FetchFailure::SessionEnded => fatal(failure),
            other => Self::Again(other),
        }
    }

    const fn written(failure: WriteFailure) -> Self {
        match failure {
            WriteFailure::Full => FULL,
            WriteFailure::Other => Self::Again(FetchFailure::Unknown),
        }
    }
}

const fn stop_of(failure: PlanFailure) -> Stop {
    match failure {
        PlanFailure::Offline => Stop::Offline,
        other => Stop::Failed(other.failure()),
    }
}

/// An event or a write the downloads object refuses is the work of a chapter that was paused or
/// deleted meanwhile (the late events of its notes): the work is dropped, not failed.
const fn refused(error: &DownloadError) -> Stop {
    match error {
        DownloadError::NoDownload | DownloadError::Refused(_) => Stop::Dropped,
        _ => Stop::Failed(Failure::Unknown),
    }
}

fn count_of(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// One chapter being worked on, under the scope the engine started in.
#[derive(Debug)]
pub(super) struct Task {
    shared: Arc<Shared>,
    scope: RequestScope,
    chapter: ChapterId,
}

impl Task {
    pub(super) const fn new(shared: Arc<Shared>, scope: RequestScope, chapter: ChapterId) -> Self {
        Self {
            shared,
            scope,
            chapter,
        }
    }

    /// The chapter, from its plan to its end, and what that came to reported.
    pub(super) async fn execute(self) -> ChapterId {
        let ended = self.process().await;
        settle(&self, ended);
        self.chapter
    }

    fn downloads(&self) -> &Downloads {
        &self.shared.downloads
    }

    fn limits(&self) -> &Limits {
        &self.shared.limits
    }

    fn paused(&self) -> Paused {
        (Owner::of(self.scope.user_id()), self.chapter.clone())
    }

    /// Whether the server answers. A request that finds the server gone says so before it fails, so
    /// one that could not connect while this holds was to another host.
    fn has_server(&self) -> bool {
        self.shared.gear.reach.watch().current() == Link::Reachable
    }

    /// A write is dropped when the session it started in is over (a sign-out or a server
    /// change).
    fn guard(&self) -> Result<(), Stop> {
        let current = self.shared.gear.scopes.current();
        let same = self.scope.is_current(&current);
        same.then_some(()).ok_or(Stop::Dropped)
    }

    /// Lets a file start only while the rule of the book type allows it (`DOWN-C13`). The
    /// engine gates a chapter before it takes a slot; this is the gate in front of each file of
    /// a chapter that already runs, so a file in transfer ends and the next one holds.
    fn admit(&self) -> Result<(), Stop> {
        let gear = &self.shared.gear;
        let book = gear.kinds.book_type_of(&self.chapter);
        match gear.policy.current().verdict(book) {
            Verdict::Allow | Verdict::Undecided => Ok(()),
            Verdict::Hold => Err(Stop::Held),
        }
    }

    async fn process(&self) -> Result<(), Stop> {
        let sources = plan_with_retries(self).await?;
        self.record(&sources)?;
        transfer_all(self, &sources).await?;
        self.finish()
    }

    /// Stores the files the manifest names; the chapter has none done yet that it did not have.
    fn record(&self, sources: &[Source]) -> Result<(), Stop> {
        self.guard()?;
        let names = sources.iter().map(|source| source.name.clone()).collect();
        let planned = self.downloads().plan(&self.chapter, names);
        planned.map_err(|error| refused(&error))?;
        let adopted = self.downloads().adopt(&self.chapter, sources);
        adopted.map_err(|error| refused(&error))?;
        self.advance()
    }

    /// Every file has its final name and its length: the chapter is done.
    fn finish(&self) -> Result<(), Stop> {
        self.guard()?;
        let reported = self.downloads().report(&self.chapter, Event::Finished);
        reported.map(drop).map_err(|error| refused(&error))
    }

    /// One attempt at the manifest, inside one of the slots for manifests (`DOWN-C12`: four at a
    /// time).
    async fn manifest(&self) -> Result<Vec<Source>, PlanFailure> {
        let slot = self.shared.planning.acquire().await;
        let _slot = slot.map_err(|_| PlanFailure::Unknown)?;
        let manifests = &self.shared.gear.manifests;
        manifests
            .plan(&self.chapter, self.limits().manifest_receive)
            .await
    }

    /// Stores how far the files are.
    fn advance(&self) -> Result<(), Stop> {
        self.guard()?;
        let record = self.downloads().record(&self.chapter);
        let record = record
            .map_err(|error| refused(&error))?
            .ok_or(Stop::Dropped)?;
        let finished = record.files.iter().filter(|file| file.length.is_some());
        let progress = Progress::new(count_of(finished.count()), count_of(record.files.len()));
        let reported = self
            .downloads()
            .report(&self.chapter, Event::Advanced(progress));
        reported.map(drop).map_err(|error| refused(&error))
    }

    /// A file that an earlier run finished, and that is on disk with the stored length.
    fn is_kept(&self, source: &Source) -> bool {
        let stored = self.downloads().record(&self.chapter).ok().flatten();
        let stored = stored.and_then(|record| length_of(&record.files, source));
        let on_disk = self.shared.files().length(&self.chapter, &source.name);
        stored.is_some() && stored == on_disk
    }

    /// One try: open the file, check the room, write a temporary file, check its length, and
    /// only then give it its final name. A try that fails after the file was opened leaves no
    /// file: the temporary one goes with the value that holds it.
    async fn attempt(&self, source: &Source) -> Result<ByteCount, Try> {
        let network = &self.shared.gear.network;
        let opened = network.open(&source.url, self.limits().file_receive).await;
        let Incoming { declared, mut body } = opened.map_err(Try::of)?;
        let incoming = declared.or(source.size);
        let reservation = Reservation::take(&self.shared.reserved, incoming);
        // The file is judged with what the transfers already running declared, so that four
        // chapters cannot each take the last of the room. A transfer's declared length stays
        // reserved while it writes, and the disk already shows its written bytes as used, so
        // the check is on the cautious side.
        let others = reservation.others();
        let room = has_room(
            self.shared.gear.sink.free(),
            Some(needed(incoming, others)),
            self.limits(),
        );
        room.then_some(()).ok_or(FULL)?;
        let sink = &self.shared.gear.sink;
        let mut partial = sink.create(&self.chapter).await.map_err(Try::written)?;
        let written = copy(&mut *body, &mut *partial).await?;
        let whole = is_complete(written, declared, source.size);
        whole
            .then_some(())
            .ok_or(Try::Again(FetchFailure::Unknown))?;
        finish(self, partial, source.name.clone()).await
    }
}

/// Gives the file its final name in a task of its own, which goes on when the transfer is stopped:
/// what was handed to the disk cannot be taken back, and it can bring the directory of a chapter back
/// after a delete removed it (#864). So the end of it sweeps, and the run waits for it.
async fn finish(task: &Task, partial: Box<dyn Partial>, name: FileName) -> Result<ByteCount, Try> {
    let held = Arc::clone(&task.shared.finishing).read_owned().await;
    let (shared, chapter) = (Arc::clone(&task.shared), task.chapter.clone());
    let named = tokio::spawn(async move {
        let _held = held;
        let done = partial.finish(&name).await;
        shared.downloads.sweep_deleted(&chapter);
        done
    });
    let done = named.await.unwrap_or(Err(WriteFailure::Other));
    done.map_err(Try::written)
}

/// Bytes held back for a file in transfer; dropping it gives them back.
struct Reservation<'held> {
    held: &'held AtomicU64,
    bytes: u64,
    others: u64,
}

impl<'held> Reservation<'held> {
    fn take(held: &'held AtomicU64, incoming: Option<ByteCount>) -> Self {
        let bytes = incoming.map_or(0, ByteCount::get);
        let others = held.fetch_add(bytes, Ordering::SeqCst);
        Self {
            held,
            bytes,
            others,
        }
    }

    /// What the transfers that reserved before this one hold.
    const fn others(&self) -> ByteCount {
        ByteCount::new(self.others)
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.held.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

fn length_of(files: &[FileRecord], source: &Source) -> Option<ByteCount> {
    files.iter().find(|file| file.name == source.name)?.length
}

/// The wait before a try that follows a failed one: none before the first.
async fn pause(task: &Task, tried: u32) {
    let delay = task.limits().retry_delay;
    let wait: Duration = delay.saturating_mul(u32::from(tried > 0));
    tokio::time::sleep(wait).await;
}

/// The manifest, with its retries (`DOWN-C12`): a timeout or a busy server is tried again, up to
/// the limit of retries, with the delay between tries.
async fn plan_with_retries(task: &Task) -> Result<Vec<Source>, Stop> {
    let mut last = PlanFailure::Unknown;
    for tried in 0..=task.limits().manifest_retries {
        pause(task, tried).await;
        match task.manifest().await {
            Ok(sources) => return Ok(sources),
            Err(found) if found.is_transient() => last = found,
            Err(found) => return Err(stop_of(found)),
        }
    }
    Err(stop_of(last))
}

/// Every file in turn, the progress stored after each.
async fn transfer_all(task: &Task, sources: &[Source]) -> Result<(), Stop> {
    for source in sources {
        transfer(task, source).await?;
        task.advance()?;
    }
    Ok(())
}

/// One file: kept when it is already complete, else fetched, and then stored with its length
/// (`DOWN-C8`).
async fn transfer(task: &Task, source: &Source) -> Result<(), Stop> {
    if task.is_kept(source) {
        return Ok(());
    }
    let length = fetch(task, source).await?;
    task.guard()?;
    let done = Finished {
        name: source.name.clone(),
        length,
    };
    let stored = task.downloads().complete(&task.chapter, &done);
    stored.map_err(|error| refused(&error))?;
    task.downloads().pauses.forget(&task.paused());
    Ok(())
}

/// The file with the tries it has (`DOWN-C12`: three in all).
async fn fetch(task: &Task, source: &Source) -> Result<ByteCount, Stop> {
    let mut last = FetchFailure::Unknown;
    for tried in 0..task.limits().file_tries {
        pause(task, tried).await;
        // A hold before a retry ends the work as held, so it spends no try and fails nothing.
        task.admit()?;
        match task.attempt(source).await {
            Ok(length) => return Ok(length),
            Err(Try::Final(stop)) => return Err(stop),
            Err(Try::Again(failure)) => last = failure,
        }
    }
    Err(Stop::Failed(last.failure()))
}

/// Writes the body into the file, and counts what was written.
async fn copy(body: &mut dyn Body, partial: &mut dyn Partial) -> Result<ByteCount, Try> {
    let mut written = ByteCount::default();
    while let Some(chunk) = body.next().await.map_err(Try::of)? {
        partial.write(&chunk).await.map_err(Try::written)?;
        let bytes = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        written = written.plus(ByteCount::new(bytes));
    }
    Ok(written)
}

/// Reports how the work ended. An event the downloads object refuses is the work of a chapter
/// that was paused or deleted meanwhile, and is let go; so is anything after the session ended.
fn settle(task: &Task, ended: Result<(), Stop>) {
    let event = match ended {
        Err(Stop::Failed(failure)) => Some(Event::Stopped(failure)),
        Err(Stop::Offline) => Some(Event::Blocked(Waiting::Connection)),
        Err(Stop::Held) => Some(Event::Blocked(Waiting::UnmeteredNetwork)),
        Ok(()) | Err(Stop::Dropped) => None,
    };
    // Before the state is stored: the gate must not see the chapter wait with no pause.
    rest(task, ended);
    if let Some(event) = event.filter(|_| task.guard().is_ok()) {
        let reported = task.downloads().report(&task.chapter, event);
        // Deleted meanwhile: the pause it was just given is of no chapter.
        let gone = reported == Err(DownloadError::NoDownload);
        gone.then(|| task.downloads().pauses.forget(&task.paused()));
    }
    sweep(task);
}

/// Pauses the chapter when a host that is not the server could not be reached (#864), and ends the
/// pauses of one that ended.
fn rest(task: &Task, ended: Result<(), Stop>) {
    let pauses = &task.downloads().pauses;
    match ended {
        Err(Stop::Offline) if task.has_server() => pauses.grow(task.paused(), task.limits()),
        Ok(()) | Err(Stop::Failed(_)) => pauses.forget(&task.paused()),
        _ => (),
    }
}

/// A chapter nobody has a record of has no files: a write that came after the delete is removed.
/// The records of every owner are asked, since the files are the chapter's: after a sign-out or
/// a change of user the current owner has no record of a chapter another user finished, and that
/// user's files stay (#761).
fn sweep(task: &Task) {
    task.downloads().sweep_deleted(&task.chapter);
}
