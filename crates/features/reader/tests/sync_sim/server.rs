//! The model of the api behind the port of the sync, with the faults of a request.
//!
//! It also says, for each request, whether the open chapter of the device reads from the server's position:
//! the server answered for it before its user moved, or accepted a save of it. Only then may a
//! push be written over a row the device never had.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use gatuno_core::{ChapterId, ErrorCode};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, MarkOutcome, Outcome, PullAnswer, PushAnswer, Scope, SyncError,
    SyncFuture, SyncServer,
};
use gatuno_store::Database;
use gatuno_testkit::time::sleep;

use super::device::{Switch, guest, stamps, user_number};
use super::model::{CHAPTERS, Readers, Server, batch, delete, keeps_notes, mark};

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
    /// "Too many requests", with this wait in seconds.
    Throttled(u64),
    /// The answer comes after this many seconds.
    Slow(u64),
    /// The process dies before the request arrives.
    DiesBefore,
    /// The process dies after the server did it.
    DiesAfter,
    /// The user signs out while it is out.
    SignOut,
    /// Another device deletes a chapter while it is out.
    Delete(u32),
}

/// Whether the user of an open chapter moved.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum User {
    /// Not yet.
    #[default]
    Still,
    /// Yes.
    Moved,
}

/// Where an open chapter reads from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// This device.
    #[default]
    Local,
    /// The server.
    Server,
}

/// Whether somebody is on the screen of an open chapter.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Away {
    /// It is read.
    #[default]
    Here,
    /// It was left: it counts for the next request that carries it, or the next pull.
    Leaving,
    /// That is over, or there was none to come.
    Gone,
}

/// What the server knows of an open chapter of a device.
#[derive(Debug, Default, Clone, Copy)]
pub struct Reading {
    /// Which opening it is; a new one for each chapter opened.
    pub opening: u64,
    /// The chapter.
    pub chapter: u32,
    /// Whether the user moved.
    pub user: User,
    /// Whether it reads from the server's position.
    pub position: Position,
    /// Whether it was left.
    pub away: Away,
}

/// The parts of a device a request touches.
#[derive(Debug)]
pub struct Line {
    /// The device.
    pub device: usize,
    /// The faults of its next requests.
    pub faults: Mutex<VecDeque<Fault>>,
    /// Its open chapters: the one on the screen and those left under it.
    pub reading: Mutex<Vec<Reading>>,
    /// Set when the process is to die.
    pub died: Mutex<bool>,
    /// Its session.
    pub switch: Arc<Switch>,
    /// Its store.
    pub database: Arc<Database>,
}

/// The server as one device sees it.
#[derive(Debug)]
pub struct Api {
    /// The server all devices share.
    pub server: Arc<Mutex<Server>>,
    /// The device.
    pub line: Arc<Line>,
}

/// Whether one of the open chapters `reading` reads `chapter` from the server's position.
fn reads(reading: &[Reading], chapter: u32) -> bool {
    reading.iter().any(|now| {
        now.position == Position::Server && now.away != Away::Gone && chapter == now.chapter
    })
}

impl Line {
    /// No request is to come for the chapters that were left.
    pub fn forget_left(&self) {
        let mut reading = locked(&self.reading);
        for now in reading.iter_mut().filter(|now| now.away == Away::Leaving) {
            now.away = Away::Gone;
        }
    }

    /// A request that was sent with `asked` open and carried `rows` was answered.
    fn carried(&self, asked: &[Reading], rows: &[ChapterProgress]) {
        let carries = |chapter| {
            rows.is_empty()
                || rows
                    .iter()
                    .any(|row| super::model::number_of(&row.chapter) == chapter)
        };
        let over: Vec<u64> = asked
            .iter()
            .filter(|now| now.away == Away::Leaving && carries(now.chapter))
            .map(|now| now.opening)
            .collect();
        let mut reading = locked(&self.reading);
        for now in reading.iter_mut() {
            if now.away == Away::Leaving && over.contains(&now.opening) {
                now.away = Away::Gone;
            }
        }
    }
}

/// The lock of the server or of a part of a line.
pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("lock")
}

const fn failed(code: ErrorCode) -> SyncError {
    SyncError::Request(code)
}

/// The rows the server gets to write of a request with `fault`.
fn written(fault: Fault, rows: &[ChapterProgress]) -> &[ChapterProgress] {
    let part = (fault == Fault::Partial).then_some(rows.len().div_ceil(2));
    part.and_then(|part| rows.get(..part)).unwrap_or(rows)
}

/// A push of `sent`, which may write over a row the device never had only when its open chapter
/// reads from the server's position.
fn write(
    server: &mut Server,
    who: (usize, usize),
    (reading, since, sent): (&[Reading], Option<&str>, &[ChapterProgress]),
) -> PushAnswer {
    let read = |row: &ChapterProgress| reads(reading, super::model::number_of(&row.chapter));
    server.readers = if sent.iter().any(read) {
        Readers::Follow
    } else {
        Readers::Alone
    };
    server.push(who, (since, sent))
}

fn accepted_of(answer: &PushAnswer) -> Vec<u32> {
    let accepted = answer.outcomes.iter().filter_map(|outcome| match outcome {
        Outcome::Accepted(row) => Some(super::model::number_of(&row.chapter)),
        _ => None,
    });
    accepted.collect()
}

impl Api {
    fn die(&self) -> SyncError {
        *locked(&self.line.died) = true;
        failed(ErrorCode::Transient)
    }

    /// Notes what the store has of the server's rows by now.
    fn has(&self) {
        let had = stamps(&self.line.database);
        let device = self.line.device;
        let mut server = locked(&self.server);
        server
            .had
            .extend(had.into_iter().map(|stamp| (device, stamp)));
    }

    fn before(&self, fault: Fault) -> Result<(), SyncError> {
        if let Fault::Delete(number) = fault {
            delete(&mut locked(&self.server), (1, number % CHAPTERS));
        }
        let failure = match fault {
            Fault::Offline => Some(failed(ErrorCode::Offline)),
            Fault::Failed => Some(failed(ErrorCode::ServerError)),
            Fault::Throttled(wait) => Some(SyncError::Throttled(Some(Duration::from_secs(wait)))),
            Fault::DiesBefore => Some(self.die()),
            _ => None,
        };
        failure.map_or(Ok(()), Err)
    }

    fn after<T>(&self, fault: Fault, answer: T) -> Result<T, SyncError> {
        match fault {
            Fault::Lost | Fault::Partial => Err(failed(ErrorCode::ServerError)),
            Fault::DiesAfter => Err(self.die()),
            Fault::SignOut => {
                self.line.switch.set(guest(u64::MAX));
                Ok(answer)
            }
            _ => Ok(answer),
        }
    }

    /// One request; the answer may come late.
    async fn request<T>(
        &self,
        fault: Fault,
        work: impl FnOnce(&mut Server) -> T,
    ) -> Result<T, SyncError> {
        self.has();
        let before = self.before(fault);
        before.inspect_err(|_| self.line.forget_left())?;
        let answer = work(&mut locked(&self.server));
        if let Fault::Slow(seconds) = fault {
            sleep(Duration::from_secs(seconds)).await;
        }
        let answer = self.after(fault, answer);
        answer.inspect_err(|_| self.line.forget_left())
    }

    fn fault(&self) -> Fault {
        locked(&self.line.faults).pop_front().unwrap_or(Fault::None)
    }

    /// The server answered a request sent while the openings `asked` were there.
    fn answered(&self, asked: &[Reading], accepted: &[u32]) {
        let mut reading = locked(&self.line.reading);
        for now in reading.iter_mut() {
            let was = asked.iter().any(|each| each.opening == now.opening);
            if was && (now.user == User::Still || accepted.contains(&now.chapter)) {
                now.position = Position::Server;
            }
        }
    }

    fn open_now(&self) -> Vec<Reading> {
        locked(&self.line.reading).clone()
    }

    async fn pulled(&self, scope: &Scope, since: Option<&str>) -> Result<PullAnswer, SyncError> {
        let (who, asked) = (user_number(scope.user()), self.open_now());
        let fault = self.fault();
        let answer = self
            .request(fault, |server| server.pull(who, since))
            .await?;
        self.answered(&asked, &[]);
        self.line.carried(&asked, &[]);
        Ok(answer)
    }

    async fn pushed(
        &self,
        scope: &Scope,
        (since, rows): (Option<&str>, &[ChapterProgress]),
    ) -> Result<PushAnswer, SyncError> {
        let who = (self.line.device, user_number(scope.user()));
        let asked = self.open_now();
        let fault = self.fault();
        if fault != Fault::Offline {
            keeps_notes(&mut locked(&self.server), who, rows);
        }
        let sent = written(fault, rows);
        let answer = self
            .request(fault, |server| write(server, who, (&asked, since, sent)))
            .await?;
        let accepted = accepted_of(&answer);
        self.answered(&asked, &accepted);
        self.resends(&asked, &answer);
        self.line.carried(&asked, rows);
        Ok(answer)
    }

    /// A conflict of a reader that reads from the server's position is sent once more on the
    /// server's stamp, which the device keeps as the base if that send fails: the user's move is
    /// the newer one then, so writing it later over that row is the rule and no loss.
    fn resends(&self, reading: &[Reading], answer: &PushAnswer) {
        let conflicts = answer.outcomes.iter().filter_map(|outcome| match outcome {
            Outcome::Conflict(row) => Some(row),
            _ => None,
        });
        let device = self.line.device;
        let had = conflicts
            .filter(|row| reads(reading, super::model::number_of(&row.chapter)))
            .map(|row| (device, row.stamp.as_str().to_owned()));
        locked(&self.server).had.extend(had);
    }

    async fn batched(&self, scope: &Scope, ids: &[ChapterId]) -> Result<BatchAnswer, SyncError> {
        let who = user_number(scope.user());
        let fails = locked(&self.server).fails_on(ids);
        let fault = self.fault();
        let answer = self
            .request(fault, |server| batch(server, who, ids))
            .await?;
        let failure = fails.then_some(failed(ErrorCode::ServerError));
        failure.map_or(Ok(answer), Err)
    }

    async fn one(&self, scope: &Scope, wanted: &ChapterId) -> Result<MarkOutcome, SyncError> {
        let who = user_number(scope.user());
        let fails = locked(&self.server).fails_on(std::slice::from_ref(wanted));
        let failure = fails.then_some(failed(ErrorCode::ServerError));
        failure.map_or(Ok(()), Err)?;
        let fault = self.fault();
        self.request(fault, |server| mark(server, who, wanted))
            .await
    }
}

impl SyncServer for Api {
    fn mark_gap(&self) -> Duration {
        Duration::ZERO
    }

    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        Box::pin(self.pulled(scope, since))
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
        Box::pin(self.batched(scope, chapters))
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        Box::pin(self.one(scope, chapter))
    }
}
