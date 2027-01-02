//! The model behind the port of the sync, with the faults of a request.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use gatuno_core::{ChapterId, ErrorCode};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, MarkOutcome, Progress, PullAnswer, PushAnswer, Scope, SyncError,
    SyncFuture, SyncServer, SyncState, UserKey,
};
use gatuno_store::Database;
use tokio::task::yield_now;

use super::common::{ADA, BOB, image, scope_at, user};
use super::device::{Switch, stamps};
use super::model::{CHAPTERS, Server, batch, delete, keeps_notes, mark};

/// What goes wrong with one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Nothing.
    None,
    /// Never delivered.
    Offline,
    /// A 5xx with nothing done.
    Failed,
    /// Done, and the answer is lost.
    Lost,
    /// A 5xx after a part of the rows was written.
    Partial,
    /// The process dies before the request arrives.
    DiesBefore,
    /// The process dies after the server did it.
    DiesAfter,
    /// The user signs out while it is out.
    SignOut,
    /// Another device deletes a chapter while it is out.
    Delete(u32),
    /// The reader moves while it is out: chapter and page.
    Move(u32, u32),
}

/// The number of a user of the test: 0 is the guest.
#[must_use]
pub fn number_of(key: &UserKey) -> usize {
    let ada = usize::from(*key == user(ADA));
    let bob = usize::from(*key == user(BOB)).saturating_mul(2);
    ada.saturating_add(bob)
}

/// The key of a user of the test.
#[must_use]
pub fn key(number: usize) -> UserKey {
    match number {
        0 => UserKey::Guest,
        1 => user(ADA),
        _ => user(BOB),
    }
}

/// The rows the server gets to write of a request with `fault`.
fn written(fault: Fault, rows: &[ChapterProgress]) -> &[ChapterProgress] {
    let part = (fault == Fault::Partial).then_some(rows.len().div_ceil(2));
    part.and_then(|part| rows.get(..part)).unwrap_or(rows)
}

/// The server as one run of one device sees it.
#[derive(Debug)]
pub struct Api {
    /// The server all devices share.
    pub server: Arc<Mutex<Server>>,
    /// The device.
    pub device: usize,
    /// The faults of the next requests.
    pub faults: Mutex<VecDeque<Fault>>,
    /// The object of the device, for a move during a request.
    pub progress: Progress,
    /// The session of the device.
    pub switch: Arc<Switch>,
    /// The store of the device.
    pub database: Arc<Database>,
    /// Set when the process is to die.
    pub died: Mutex<Option<()>>,
}

/// The lock of the server.
///
/// # Panics
/// Never: no holder panics.
pub fn locked(server: &Mutex<Server>) -> MutexGuard<'_, Server> {
    server.lock().expect("lock")
}

const fn failed(code: ErrorCode) -> SyncError {
    SyncError::Request(code)
}

impl Api {
    fn fault(&self) -> Fault {
        let mut faults = self.faults.lock().expect("lock");
        faults.pop_front().unwrap_or(Fault::None)
    }

    fn die(&self) -> SyncError {
        *self.died.lock().expect("lock") = Some(());
        failed(ErrorCode::Transient)
    }

    /// Notes what the store has of the server's rows by now.
    fn has(&self) {
        let had = stamps(&self.database);
        let device = self.device;
        let mut server = locked(&self.server);
        server
            .had
            .extend(had.into_iter().map(|stamp| (device, stamp)));
    }

    /// The device keeps a note of the rows of a request, unless it is never delivered.
    fn noted(&self, who: (usize, usize), rows: &[ChapterProgress]) {
        let next = self.faults.lock().expect("lock").front().copied();
        let sent = (next != Some(Fault::Offline)).then_some(rows);
        keeps_notes(&mut locked(&self.server), who, sent.unwrap_or_default());
    }

    /// What happens before the server looks at the request.
    fn before(&self, fault: Fault) -> Result<(), SyncError> {
        match fault {
            Fault::Delete(number) => self.deletes(number % CHAPTERS),
            Fault::Move(number, page) => self.moves(number % CHAPTERS, page),
            _ => (),
        }
        let failure = match fault {
            Fault::Offline => Some(failed(ErrorCode::Offline)),
            Fault::Failed => Some(failed(ErrorCode::ServerError)),
            Fault::DiesBefore => Some(self.die()),
            _ => None,
        };
        failure.map_or(Ok(()), Err)
    }

    /// What happens to the answer.
    fn after<T>(&self, fault: Fault, answer: T) -> Result<T, SyncError> {
        match fault {
            Fault::Lost | Fault::Partial => Err(failed(ErrorCode::ServerError)),
            Fault::DiesAfter => Err(self.die()),
            Fault::SignOut => Ok(self.signs_out(answer)),
            _ => Ok(answer),
        }
    }

    fn signs_out<T>(&self, answer: T) -> T {
        self.switch.set(scope_at(u64::MAX, &UserKey::Guest));
        answer
    }

    fn deletes(&self, number: u32) {
        delete(&mut locked(&self.server), (1, number));
    }

    fn moves(&self, number: u32, page: u32) {
        // What the store has of the server's rows is noted before the move is saved over one.
        self.has();
        let scope = self.progress.scope();
        let who = number_of(scope.user());
        let saved = self.progress.save(&scope, &image((number, 10, page)));
        let kept = saved.expect("save");
        // A move made while the reader had something to see is not kept.
        let stored = kept.page == page && kept.sync == SyncState::Unsynced;
        stored.then(|| self.chose((who, number), page));
    }

    fn chose(&self, (who, number): (usize, u32), page: u32) {
        let mut server = locked(&self.server);
        server.chosen.insert((who, number, page));
        server.unsent.insert((self.device, who, number), page);
    }

    /// One request, which lets others run before and after it.
    async fn request<T>(&self, work: impl FnOnce(&mut Server, Fault) -> T) -> Result<T, SyncError> {
        let fault = self.fault();
        self.has();
        yield_now().await;
        self.before(fault)?;
        let answer = work(&mut locked(&self.server), fault);
        yield_now().await;
        self.after(fault, answer)
    }

    async fn pushed(
        &self,
        scope: &Scope,
        (since, rows): (Option<&str>, &[ChapterProgress]),
    ) -> Result<PushAnswer, SyncError> {
        let who = (self.device, number_of(scope.user()));
        self.noted(who, rows);
        self.request(move |server, fault| server.push(who, (since, written(fault, rows))))
            .await
    }

    async fn batch(&self, scope: &Scope, ids: &[ChapterId]) -> Result<BatchAnswer, SyncError> {
        let who = number_of(scope.user());
        let fails = locked(&self.server).fails_on(ids);
        let answer = self.request(|server, _| batch(server, who, ids)).await?;
        let failure = fails.then_some(failed(ErrorCode::ServerError));
        failure.map_or(Ok(answer), Err)
    }

    async fn one(&self, scope: &Scope, wanted: &ChapterId) -> Result<MarkOutcome, SyncError> {
        let who = number_of(scope.user());
        let fails = locked(&self.server).fails_on(std::slice::from_ref(wanted));
        let failure = fails.then_some(failed(ErrorCode::ServerError));
        failure.map_or(Ok(()), Err)?;
        self.request(|server, _| mark(server, who, wanted)).await
    }
}

impl SyncServer for Api {
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        let who = number_of(scope.user());
        Box::pin(self.request(move |server, _| server.pull(who, since)))
    }

    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        pushed: (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(self.pushed(scope, pushed))
    }

    fn mark_batch<'call>(
        &'call self,
        scope: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        Box::pin(self.batch(scope, chapters))
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        Box::pin(self.one(scope, chapter))
    }
}
