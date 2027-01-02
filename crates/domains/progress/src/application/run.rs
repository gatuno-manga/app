//! One run (`SYNC-C2`, `SYNC-C8`, #487): the rows that wait are pushed, at most
//! [`ROWS_PER_PUSH`] per request, each answer is merged with what it pulled, and then the read
//! marks are sent. With no row to send the run is one pull.

use std::collections::{HashSet, VecDeque};

use gatuno_core::{ChapterId, ErrorCode};

use crate::application::progress::{Operation, Progress};
use crate::domain::{
    Answered, Applied, BatchAnswer, ChapterProgress, MARKS_PER_BATCH, MarkOutcome, Prepared, Pull,
    PushAnswer, ROWS_PER_PUSH, ReadMark, Resend, SINGLES_PER_RUN, Scope, Sent, SyncError,
    SyncServer, WriteError,
};

/// A chapter to send, and whether it is sent for the second time in this run.
#[derive(Debug, Clone)]
struct Queued {
    chapter: ChapterId,
    time: Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Time {
    First,
    Again,
}

/// What a run knows while it goes.
struct Run<'run> {
    operation: &'run Operation,
    server: &'run dyn SyncServer,
    queue: VecDeque<Queued>,
    /// The requests made.
    requests: usize,
}

impl Operation {
    /// One whole run for the user of the operation: pushes every row that waits and merges what
    /// the same answers pull, then sends the read marks that wait. A guest has nothing to send
    /// and no request is made.
    ///
    /// Two runs at once take turns, so the saves of a chapter reach the server in their order.
    /// What starts a run, and that no second one of a scope is started, is the triggers'
    /// ([`Progress::start_sync`]).
    ///
    /// # Errors
    /// [`SyncError`]: a request that failed, or an answer that cannot be taken, stores nothing
    /// of it, and every row it had stays to be sent; what earlier requests stored stays.
    pub async fn sync(&self, server: &dyn SyncServer) -> Result<(), SyncError> {
        whole_run(self, server).await
    }

    /// Pulls what changed on the server since the cursor of the user, merges it and adopts the
    /// guest's rows and read marks, all in one transaction with the new cursor: the request of a
    /// run with nothing to send (#548). It takes no turn: what two pulls store in any order is
    /// the same. A guest has nothing to pull and no request is sent.
    ///
    /// # Errors
    /// [`SyncError`], with nothing stored: also [`WriteError::Cancelled`] after a cancel, and
    /// [`WriteError::Stale`] after a sign-out or a change of user.
    pub async fn pull(&self, server: &dyn SyncServer) -> Result<(), SyncError> {
        pull_only(self, server).await
    }
}

/// [`Operation::sync`].
async fn whole_run(operation: &Operation, server: &dyn SyncServer) -> Result<(), SyncError> {
    operation.live()?;
    let opened = operation.progress().openings_asked();
    let guest = operation.scope().user().is_guest();
    let turn = operation.run(operation.progress().volatile.turn.lock());
    let _turn = turn.await.map_err(|_| WriteError::Cancelled)?;
    let run = (!guest).then(|| Run::new(operation, server)).transpose()?;
    let Some(run) = run else {
        return Ok(());
    };
    send_rows(run).await?;
    send_marks(operation, server, opened).await
}

/// Whether a chapter was opened since `opened` were: the run that brings its position goes
/// before the marks that are left, which the run after it sends.
fn opening_waits(operation: &Operation, opened: u64) -> bool {
    operation.progress().openings_asked() != opened
}

/// [`Operation::pull`].
async fn pull_only(operation: &Operation, server: &dyn SyncServer) -> Result<(), SyncError> {
    operation.live()?;
    let scope = operation.scope();
    let run = (!scope.user().is_guest()).then(|| Run {
        operation,
        server,
        queue: VecDeque::new(),
        requests: 0,
    });
    let Some(mut run) = run else {
        return Ok(());
    };
    let prepared = operation.progress().store.prepare(scope, &[])?;
    run.request(prepared, &HashSet::new()).await
}

/// Whether the request surely left the server as it was: it was never delivered, or it was
/// refused whole before it was looked at.
const fn not_applied(error: SyncError) -> bool {
    match error {
        SyncError::Throttled(_) => true,
        SyncError::Request(code) => matches!(
            code,
            ErrorCode::Offline
                | ErrorCode::NoServer
                | ErrorCode::Tls
                | ErrorCode::Unauthorized
                | ErrorCode::NoAccess
                | ErrorCode::NotFound
                | ErrorCode::Validation
        ),
        _ => false,
    }
}

impl<'run> Run<'run> {
    fn new(operation: &'run Operation, server: &'run dyn SyncServer) -> Result<Self, SyncError> {
        let progress = operation.progress();
        let scope = operation.scope();
        let waiting = progress.store.unsynced_progress(scope.user())?;
        let waiting = waiting
            .into_iter()
            .filter(|row| !progress.volatile.is_refused(scope.user(), row));
        Ok(Self {
            operation,
            server,
            queue: waiting.map(|row| first_time(row.chapter)).collect(),
            requests: 0,
        })
    }

    /// The next chapters to send. One whose reader has something to see stays for a later run.
    fn take(&mut self) -> Vec<Queued> {
        let openings = &self.operation.progress().volatile.openings;
        let held = openings.held(self.operation.scope());
        self.queue.retain(|each| !held.contains(&each.chapter));
        let many = self.queue.len().min(ROWS_PER_PUSH);
        self.queue.drain(..many).collect()
    }

    async fn send(&self, prepared: &Prepared) -> Result<PushAnswer, SyncError> {
        let sent = deliver(self.server, self.operation.scope(), prepared);
        let answer = self.operation.run(sent).await;
        answer.map_err(|_| WriteError::Cancelled)?
    }

    /// One request and its answer. `first` are the chapters sent for the first time.
    async fn request(
        &mut self,
        prepared: Prepared,
        first: &HashSet<ChapterId>,
    ) -> Result<(), SyncError> {
        let scope = self.operation.scope();
        let openings = &self.operation.progress().volatile.openings;
        let before = openings.numbers(scope);
        // What was being read from the server's position when the rows went out.
        let known = openings.known(scope);
        let sent = self.send(&prepared).await;
        let answer = sent.or_else(|error| forget(self.operation, &prepared, error))?;
        self.operation.live()?;
        self.requests = self.requests.saturating_add(1);
        let waiting = prepared.waiting.clone();
        let answered = self.answered((prepared, first), (&known, answer))?;
        self.take_in((&before, &waiting), answered)
    }

    /// Stores the answer and tells the readers in one step, as far as saves see it.
    fn take_in(
        &mut self,
        asked: (&HashSet<u64>, &HashSet<ChapterId>),
        answered: Answered,
    ) -> Result<(), SyncError> {
        let progress = self.operation.progress();
        let telling = progress.volatile.telling();
        let applied = progress
            .store
            .store_answer(self.operation.scope(), &answered)?;
        self.follow_up(asked, (answered, applied));
        drop(telling);
        Ok(())
    }

    /// The rows sent with what came back for each.
    fn answered(
        &self,
        (prepared, first): (Prepared, &HashSet<ChapterId>),
        (known, answer): (&HashSet<ChapterId>, PushAnswer),
    ) -> Result<Answered, SyncError> {
        let complete = answer.outcomes.len() == prepared.rows.len();
        complete.then_some(()).ok_or(SyncError::Incomplete)?;
        let openings = &self.operation.progress().volatile.openings;
        let reading = openings.known(self.operation.scope());
        // And still is: its reader neither left nor has something new to see.
        let read = known.intersection(&reading);
        let again: HashSet<&ChapterId> = read.filter(|each| first.contains(*each)).collect();
        let pushed = prepared.rows.into_iter().map(|row| sent_of(&again, row));
        Ok(Answered {
            pull: Pull {
                since: prepared.since,
                answer: answer.pulled,
            },
            pushed: pushed.zip(answer.outcomes).collect(),
        })
    }

    /// What follows a stored answer: the readers are told, the refused rows noted, the screens
    /// woken and the rows to send next queued.
    fn follow_up(
        &mut self,
        (before, waiting): (&HashSet<u64>, &HashSet<ChapterId>),
        (answered, applied): (Answered, Applied),
    ) {
        let (scope, progress) = (self.operation.scope(), self.operation.progress());
        progress.volatile.refuse(scope.user(), &answered.pushed);
        let openings = &progress.volatile.openings;
        openings.tell(scope, &applied.news);
        let answered_for =
            |chapter: &ChapterId| applied.answered.contains(chapter) || !waiting.contains(chapter);
        openings.answered(scope, (before, answered_for));
        openings.accepted(scope, (before, &applied.accepted));
        wake(progress, applied.changed);
        let adopted = applied.adopted.into_iter().map(first_time);
        self.queue.extend(adopted);
        self.queue
            .extend(applied.again.into_iter().map(second_time));
    }
}

fn sent_of(again: &HashSet<&ChapterId>, row: ChapterProgress) -> Sent {
    let resend = again.get(&row.chapter);
    let resend = resend.map_or(Resend::Never, |_| Resend::Reader);
    Sent { row, resend }
}

const fn second_time(chapter: ChapterId) -> Queued {
    Queued {
        chapter,
        time: Time::Again,
    }
}

/// Sends requests until nothing is queued; the first one is made also with nothing to send.
async fn send_rows(mut run: Run<'_>) -> Result<(), SyncError> {
    while run.requests == 0 || !run.queue.is_empty() {
        next_request(&mut run).await?;
    }
    Ok(())
}

/// The next request, if it has something to say.
async fn next_request(run: &mut Run<'_>) -> Result<(), SyncError> {
    let batch = run.take();
    let chapters: Vec<ChapterId> = batch.iter().map(|each| each.chapter.clone()).collect();
    let scope = run.operation.scope();
    let prepared = run.operation.progress().store.prepare(scope, &chapters)?;
    let first = batch.into_iter().filter(|each| each.time == Time::First);
    let first = first.map(|each| each.chapter).collect();
    if run.requests == 0 || !prepared.rows.is_empty() {
        run.request(prepared, &first).await?;
    }
    Ok(())
}

const fn first_time(chapter: ChapterId) -> Queued {
    Queued {
        chapter,
        time: Time::First,
    }
}

/// The request for what was prepared: a push, or a pull when there is no row.
async fn deliver(
    server: &dyn SyncServer,
    scope: &Scope,
    prepared: &Prepared,
) -> Result<PushAnswer, SyncError> {
    let since = prepared.since.as_deref();
    let rows = &prepared.rows;
    if !rows.is_empty() {
        return server.push(scope, (since, rows)).await;
    }
    let pulled = server.pull(scope, since).await?;
    Ok(PushAnswer {
        outcomes: Vec::new(),
        pulled,
    })
}

/// The failure of a request; a request that surely changed nothing leaves no trace of its rows.
fn forget(
    operation: &Operation,
    prepared: &Prepared,
    error: SyncError,
) -> Result<PushAnswer, SyncError> {
    let store = &operation.progress().store;
    let forgotten = not_applied(error).then(|| store.forget_unsent(operation.scope(), prepared));
    forgotten.transpose()?;
    Err(error)
}

fn wake(progress: &Progress, changed: usize) {
    if changed > 0 {
        progress.touched();
    }
}

/// Stores what the server did with `marks`.
fn store_marks(
    operation: &Operation,
    outcomes: &[(ReadMark, MarkOutcome)],
) -> Result<(), SyncError> {
    operation.live()?;
    let progress = operation.progress();
    let changed = progress.store.store_marks(operation.scope(), outcomes)?;
    wake(progress, usize::from(changed));
    Ok(())
}

/// What the answer to a batch says of each of `marks`; `None` when the server has no batch.
fn outcomes_of(marks: &[ReadMark], answer: &BatchAnswer) -> Option<Vec<(ReadMark, MarkOutcome)>> {
    let of_mark = |mark: &ReadMark| match answer {
        BatchAnswer::Each(found) => named(found, &mark.chapter),
        BatchAnswer::Refused | BatchAnswer::NoRoute => Some(MarkOutcome::Refused),
    };
    let each = marks
        .iter()
        .filter_map(|mark| of_mark(mark).map(|outcome| (mark.clone(), outcome)));
    (*answer != BatchAnswer::NoRoute).then(|| each.collect())
}

fn named(found: &[(ChapterId, MarkOutcome)], wanted: &ChapterId) -> Option<MarkOutcome> {
    let of_chapter = found.iter().find(|(chapter, _)| chapter == wanted);
    of_chapter.map(|(_, outcome)| *outcome)
}

/// Sends one batch. `false` when the server has no batch route, with nothing stored.
async fn send_batch(
    operation: &Operation,
    server: &dyn SyncServer,
    marks: &[ReadMark],
) -> Result<bool, SyncError> {
    let chapters: Vec<ChapterId> = marks.iter().map(|mark| mark.chapter.clone()).collect();
    let sent = server.mark_batch(operation.scope(), &chapters);
    let answer = operation.run(sent).await;
    let answer = answer.map_err(|_| WriteError::Cancelled)??;
    let outcomes = outcomes_of(marks, &answer);
    let stored = outcomes.map(|outcomes| store_marks(operation, &outcomes));
    Ok(stored.transpose()?.is_some())
}

/// Sends one mark and stores the answer.
async fn send_one(
    operation: &Operation,
    server: &dyn SyncServer,
    mark: &ReadMark,
) -> Result<(), SyncError> {
    let pace = operation.progress().volatile.pace(server.mark_gap());
    let waited = operation.run(pace).await;
    waited.map_err(|_| WriteError::Cancelled)?;
    let sent = server.mark_one(operation.scope(), &mark.chapter);
    let answer = operation.run(sent).await;
    let outcome = answer.map_err(|_| WriteError::Cancelled)??;
    store_marks(operation, &[(mark.clone(), outcome)])
}

/// A failure of the server on some marks is kept for the end of the run, and they go after the
/// others next time; any other failure ends the run here.
fn put_off(
    operation: &Operation,
    marks: &[ReadMark],
    sent: Result<(), SyncError>,
) -> Result<Result<(), SyncError>, SyncError> {
    let failed = sent == Err(SyncError::Request(ErrorCode::ServerError));
    if !failed {
        return sent.map(Ok);
    }
    let user = operation.scope().user();
    operation.progress().volatile.fail(user, marks);
    Ok(sent)
}

/// Sends each mark on its own, storing each answer as it comes, so a limit of the server that
/// ends the run keeps what was sent.
async fn send_each(
    operation: &Operation,
    server: &dyn SyncServer,
    (marks, opened): (&[ReadMark], u64),
) -> Result<(), SyncError> {
    let mut failure = Ok(());
    let first = marks.iter().take(SINGLES_PER_RUN);
    for mark in first.take_while(|_| !opening_waits(operation, opened)) {
        let sent = send_one(operation, server, mark).await;
        let kept = put_off(operation, std::slice::from_ref(mark), sent)?;
        failure = failure.and(kept);
    }
    failure
}

/// Sends the next batch of `left`, or every mark of it on its own when the server turns out to
/// have no batch. What is left to send then, and how the ones sent went.
async fn next_marks<'marks>(
    operation: &Operation,
    server: &dyn SyncServer,
    (left, opened): (&'marks [ReadMark], u64),
) -> Result<(&'marks [ReadMark], Result<(), SyncError>), SyncError> {
    let (chunk, rest) = left.split_at(left.len().min(MARKS_PER_BATCH));
    let sent = send_batch(operation, server, chunk).await;
    if sent == Ok(false) {
        let each = send_each(operation, server, (left, opened)).await;
        return Ok((&[], each));
    }
    let kept = put_off(operation, chunk, sent.map(drop))?;
    Ok((rest, kept))
}

async fn send_marks(
    operation: &Operation,
    server: &dyn SyncServer,
    opened: u64,
) -> Result<(), SyncError> {
    let user = operation.scope().user();
    let mut marks = operation.progress().store.marks_to_send(user)?;
    operation.progress().volatile.failed_last(user, &mut marks);
    let mut failure = Ok(());
    let mut left = marks.as_slice();
    while !left.is_empty() && !opening_waits(operation, opened) {
        let (rest, sent) = next_marks(operation, server, (left, opened)).await?;
        failure = failure.and(sent);
        left = rest;
    }
    failure
}
