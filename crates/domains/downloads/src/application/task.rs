//! The work of one chapter: its plan, then its files one after the other, then its end.
//!
//! The lints of the workspace allow one block in a function and none in a method, so the loops
//! and the branches are free functions over a [`Task`].

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{ChapterId, RequestScope};
use tokio::sync::SemaphorePermit;

use crate::application::downloads::Downloads;
use crate::application::engine::Shared;
use crate::application::fetch::fetch;
use crate::application::hold::{Leave, leave_of};
use crate::application::pauses::Paused;
use crate::domain::{
    Asked, ByteCount, DownloadError, Event, Failure, FetchFailure, FileRecord, Finished, Heard,
    Incoming, Limits, Link, Owner, PlanFailure, Planned, Progress, Source, State, Unplanned,
    Verdict, Waiting,
};

/// Why the work of a chapter stops before its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    /// The chapter fails with a reason.
    Failed(Failure),
    /// The server, or the host of a file, cannot be reached, or the server was given up after nothing but
    /// "too many requests": the chapter waits for it.
    Offline,
    /// The rule of the book type no longer allows the next file (`DOWN-G4`): the chapter waits
    /// for the unmetered network, with the files it finished kept.
    Held,
    /// The store did not take how far the chapter is (#997): it is left as it is for a later run,
    /// not failed for it.
    Unsaved,
    /// Nobody wants the work any more: the chapter was paused or deleted, or the session is over.
    Dropped,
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
        DownloadError::Store(_) => Stop::Unsaved,
        _ => Stop::Failed(Failure::Unknown),
    }
}

fn count_of(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// One chapter being worked on, under the scope the engine started in.
#[derive(Debug)]
pub(super) struct Task {
    pub(super) shared: Arc<Shared>,
    scope: RequestScope,
    pub(super) chapter: ChapterId,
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

    pub(super) fn downloads(&self) -> &Downloads {
        &self.shared.downloads
    }

    pub(super) fn limits(&self) -> &Limits {
        &self.shared.limits
    }

    fn paused(&self) -> Paused {
        (Owner::of(self.scope.user_id()), self.chapter.clone())
    }

    /// The host of the files answered: the next pause of the chapter is a first one.
    pub(super) fn reached_host(&self) {
        self.downloads().pauses.forget(&self.paused());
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
    pub(super) fn admit(&self) -> Result<(), Stop> {
        let gear = &self.shared.gear;
        let book = gear.kinds.book_type_of(&self.chapter);
        match gear.policy.current().verdict(book) {
            Verdict::Allow | Verdict::Undecided => Ok(()),
            Verdict::Hold => Err(Stop::Held),
        }
    }

    async fn process(&self) -> Result<(), Stop> {
        let planned = plan_with_retries(self).await?;
        let sources = self.record(planned)?;
        transfer_all(self, &sources).await?;
        self.finish()
    }

    /// Stores the files the manifest names and what they are made from; the chapter has none done
    /// yet that it did not have.
    fn record(&self, plan: Planned) -> Result<Vec<Source>, Stop> {
        self.guard()?;
        let placed = self.downloads().place(&self.chapter, plan.sources);
        let sources = placed.map_err(|error| refused(&error))?;
        let names = sources.iter().map(|source| source.name.clone()).collect();
        let planned = self.downloads().plan(&self.chapter, names);
        planned.map_err(|error| refused(&error))?;
        let snapshot = plan.snapshot.as_ref();
        let kept = snapshot.map(|each| self.downloads().keep(&self.chapter, each));
        kept.unwrap_or(Ok(())).map_err(|error| refused(&error))?;
        let adopted = self.downloads().adopt(&self.chapter, &sources);
        adopted.map_err(|error| refused(&error))?;
        self.advance()?;
        Ok(sources)
    }

    /// Every file has its final name and its length: the chapter is done.
    fn finish(&self) -> Result<(), Stop> {
        self.guard()?;
        let reported = self.downloads().report(&self.chapter, Event::Finished);
        reported.map(drop).map_err(|error| refused(&error))
    }

    /// Whether a request may still go out after what it waited for, which can be a minute: the
    /// session and the network may have changed meanwhile.
    fn may_ask(&self) -> Result<(), Stop> {
        self.guard()?;
        self.admit()
    }

    /// Takes in what an answer says of the limit of the server.
    fn note(&self, leave: Leave, heard: Heard) {
        self.shared.hold.note(leave, heard);
    }

    /// One request for the manifest.
    async fn manifest(&self) -> Result<Planned, Unplanned> {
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
}

fn length_of(files: &[FileRecord], source: &Source) -> Option<ByteCount> {
    files.iter().find(|file| file.name == source.name)?.length
}

/// The wait before a try that follows a failed one: none before the first.
pub(super) async fn pause(task: &Task, tried: u32) {
    let delay = task.limits().retry_delay;
    let wait: Duration = delay.saturating_mul(u32::from(tried > 0));
    tokio::time::sleep(wait).await;
}

/// The leave to ask the server for a file, once it wants requests (`DOWN-C22`).
async fn leave(task: &Task) -> Result<Leave, Stop> {
    let leave = leave_of(&task.shared.hold).await.ok_or(Stop::Offline)?;
    task.may_ask().map(|()| leave)
}

/// The same for a manifest, with one of the slots for them (`DOWN-C12`: four at a time). A chapter
/// that waits for the server holds no slot, and one that waited for a slot asks for leave again.
async fn slot(task: &Task) -> Result<(Leave, SemaphorePermit<'_>), Stop> {
    loop {
        leave_of(&task.shared.hold).await.ok_or(Stop::Offline)?;
        let slot = task.shared.planning.acquire().await;
        let slot = slot.map_err(|_| Stop::Failed(Failure::Unknown))?;
        match task.shared.hold.leave() {
            Ok(leave) => return task.may_ask().map(|()| (leave, slot)),
            Err(_) => drop(slot),
        }
    }
}

/// One try at the manifest. "Too many requests" holds the transfer and is asked again after it: it
/// ends no try.
async fn plan(task: &Task) -> Result<Result<Planned, PlanFailure>, Stop> {
    loop {
        let (leave, slot) = slot(task).await?;
        let answer = task.manifest().await;
        let heard = answer
            .as_ref()
            .map_or_else(|error| error.heard(), |_| Heard::LetThrough);
        // Before the slot is free: who gets it must know that the server wants no request.
        task.note(leave, heard);
        drop(slot);
        match answer {
            Ok(sources) => return Ok(Ok(sources)),
            Err(Unplanned::Failed(failure)) => return Ok(Err(failure)),
            Err(Unplanned::TooMany(_)) => (),
        }
    }
}

/// One request for a file, by the same rule: whoever needs the bytes waits in here.
pub(super) async fn ask(
    task: &Task,
    asked: Asked<'_>,
) -> Result<Result<Incoming, FetchFailure>, Stop> {
    let (network, receive) = (&task.shared.gear.network, task.limits().file_receive);
    loop {
        let leave = leave(task).await?;
        let answer = network.open(asked, receive).await;
        let heard = answer
            .as_ref()
            .map_or_else(|error| error.heard(), |_| Heard::LetThrough);
        task.note(leave, heard);
        match answer {
            Err(FetchFailure::TooMany(_)) => (),
            other => return Ok(other),
        }
    }
}

/// The manifest, with its retries (`DOWN-C12`): a timeout or a busy server (502, 503, 504) is
/// tried again, up to the limit of retries, with the delay between tries.
async fn plan_with_retries(task: &Task) -> Result<Planned, Stop> {
    let mut last = PlanFailure::Unknown;
    for tried in 0..=task.limits().manifest_retries {
        pause(task, tried).await;
        match plan(task).await? {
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
    task.reached_host();
    Ok(())
}

/// Reports how the work ended. An event the downloads object refuses is the work of a chapter
/// that was paused or deleted meanwhile, and is let go; so is anything after the session ended. One
/// the store refuses leaves the chapter for a later run (`unsaved.rs`).
fn settle(task: &Task, ended: Result<(), Stop>) {
    let event = match ended {
        Err(Stop::Failed(failure)) => Some(Event::Stopped(failure)),
        Err(Stop::Offline) => Some(Event::Blocked(Waiting::Connection)),
        Err(Stop::Held) => Some(Event::Blocked(Waiting::UnmeteredNetwork)),
        Ok(()) | Err(Stop::Unsaved | Stop::Dropped) => None,
    };
    // Before the state is stored: the gate must not see the chapter wait with no pause.
    rest(task, ended);
    let told = event.filter(|_| task.guard().is_ok());
    let reported = told.map(|event| task.downloads().report(&task.chapter, event));
    // Deleted meanwhile: the pause it was just given is of no chapter.
    let gone = matches!(reported, Some(Err(DownloadError::NoDownload)));
    gone.then(|| task.downloads().pauses.forget(&task.paused()));
    remember(task, ended, reported);
    sweep(task);
}

/// Notes a chapter the store did not take the state of, and ends the note of one it did.
fn remember(task: &Task, ended: Result<(), Stop>, reported: Option<Result<State, DownloadError>>) {
    let unsaved = &task.downloads().unsaved;
    match (ended, reported) {
        (Err(Stop::Unsaved), _) | (_, Some(Err(DownloadError::Store(_)))) => {
            unsaved.note(task.paused(), task.limits());
        }
        (Ok(()), _) | (_, Some(Ok(_))) => unsaved.forget(&task.paused()),
        _ => (),
    }
}

/// Pauses the chapter when a host that is not the server could not be reached (#864), or the server was
/// given up (#945), and ends the
/// pauses of one that ended.
fn rest(task: &Task, ended: Result<(), Stop>) {
    let pauses = &task.downloads().pauses;
    match ended {
        Err(Stop::Offline) if task.has_server() => {
            pauses.grow(task.paused(), (task.limits(), task.shared.hold.given_up()));
        }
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
