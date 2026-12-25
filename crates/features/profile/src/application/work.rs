//! What a screen is doing, and for which user: the refresh, the uploads and the last failure.
//!
//! Every entry names its user and is told only to that user, so what was started for one user
//! is never shown to the next, also before the task that follows the session has run.

use gatuno_account::ImageKind;
use gatuno_core::UserId;
use tokio::task::AbortHandle;

use crate::domain::{Activity, Failure, Refresh, UploadId};

/// An upload that runs. Dropping it stops its task, and with it the request and the bytes.
#[derive(Debug)]
pub(super) struct Flight {
    pub(super) upload: UploadId,
    pub(super) kind: ImageKind,
    pub(super) user: UserId,
    pub(super) task: AbortHandle,
}

impl Drop for Flight {
    fn drop(&mut self) {
        // The task that ends its own flight has no await left, so this does not cut it short.
        self.task.abort();
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Standing {
    #[default]
    Open,
    Closed,
}

/// The record of a screen.
#[derive(Debug, Default)]
pub(super) struct Work {
    standing: Standing,
    refreshed: Option<UserId>,
    flights: Vec<Flight>,
    failure: Option<(UserId, Failure)>,
    issued: u64,
    avatar_ended: Option<UploadId>,
    banner_ended: Option<UploadId>,
}

impl Work {
    /// What is done for `user`.
    pub(super) fn activity(&self, user: Option<&UserId>) -> Activity {
        let ended = self.refreshed.as_ref().filter(|each| Some(*each) == user);
        Activity {
            refresh: ended.map_or(Refresh::Running, |_| Refresh::Ended),
            uploading: self.kinds_of(user),
            failure: self.failure_of(user),
            avatar_ended: self.avatar_ended,
            banner_ended: self.banner_ended,
        }
    }

    fn kinds_of(&self, user: Option<&UserId>) -> Vec<ImageKind> {
        let own = self.flights.iter().filter(|each| Some(&each.user) == user);
        own.map(|each| each.kind).collect()
    }

    fn failure_of(&self, user: Option<&UserId>) -> Option<Failure> {
        let failed = self.failure.as_ref();
        failed
            .filter(|(owner, _)| Some(owner) == user)
            .map(|(_, failure)| *failure)
    }

    /// The id of an upload of `kind` by `user`; `None` when one runs or the screen is
    /// closed. It forgets the last failure, and the upload of `kind` of a user who left.
    pub(super) fn admit(&mut self, kind: ImageKind, user: &UserId) -> Option<UploadId> {
        let idle = !self.kinds_of(Some(user)).contains(&kind);
        (idle && self.standing == Standing::Open).then(|| self.issue(kind))
    }

    fn issue(&mut self, kind: ImageKind) -> UploadId {
        self.keep(|each| each.kind != kind);
        self.failure = None;
        self.issued = self.issued.wrapping_add(1);
        UploadId::new(self.issued)
    }

    /// Stops the uploads that are not `wanted` and notes that they ended.
    fn keep(&mut self, wanted: impl Fn(&Flight) -> bool) {
        let (kept, stopped) = std::mem::take(&mut self.flights)
            .into_iter()
            .partition(wanted);
        self.flights = kept;
        let stopped: Vec<Flight> = stopped;
        self.note_ended(&stopped);
    }

    fn note_ended(&mut self, flights: &[Flight]) {
        self.avatar_ended = last_of(flights, ImageKind::Avatar).or(self.avatar_ended);
        self.banner_ended = last_of(flights, ImageKind::Banner).or(self.banner_ended);
    }

    pub(super) fn start(&mut self, flight: Flight) {
        self.flights.push(flight);
    }

    /// Ends the upload of `upload` with what to show for it. One that was stopped meanwhile is
    /// not there any more, and leaves nothing.
    pub(super) fn end(&mut self, upload: UploadId, failure: Option<Failure>) {
        let found = self.flights.iter().position(|each| each.upload == upload);
        let ended = found.map(|index| self.flights.swap_remove(index));
        self.note_ended(ended.as_slice());
        let failed = ended.zip(failure);
        self.failure = failed
            .map(|(flight, failure)| (flight.user.clone(), failure))
            .or_else(|| self.failure.take());
    }

    /// The refresh of `user` ended.
    pub(super) fn refreshed(&mut self, user: UserId) {
        self.refreshed = Some(user);
    }

    /// The session changed and `user` is who it names now: what was done for another is stopped
    /// and forgotten, and the refresh starts over.
    pub(super) fn settle(&mut self, user: Option<&UserId>) {
        self.refreshed = None;
        self.keep(|each| Some(&each.user) == user);
        self.failure.take_if(|(owner, _)| Some(&*owner) != user);
    }

    /// Stops every upload and admits no more.
    pub(super) fn close(&mut self) {
        self.standing = Standing::Closed;
        self.keep(|_| false);
    }
}

/// The last of `flights` that is of `kind`.
fn last_of(flights: &[Flight], kind: ImageKind) -> Option<UploadId> {
    let own = flights.iter().filter(|each| each.kind == kind);
    own.map(|each| each.upload).max()
}
