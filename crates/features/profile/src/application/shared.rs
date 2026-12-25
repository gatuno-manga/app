//! What the screen and its tasks share: the ports, the record of the work and the state.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_account::{ImageKind, UploadError};
use gatuno_core::UserId;
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};

use crate::application::work::{Flight, Work};
use crate::domain::{
    Admission, Failure, FailureReason, Profiles, ServerReach, State, UploadId, Users, Watcher,
};

/// What the screen works through.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The profile and the uploads.
    pub profiles: Arc<dyn Profiles>,
    /// Who is signed in.
    pub users: Arc<dyn Users>,
    /// Whether the server answers.
    pub server: Arc<dyn ServerReach>,
}

/// Shared by the screen and its tasks. The lock of `work` is held for memory work only, and
/// taken inside the one of `state`, never the other way round.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) ports: Ports,
    state: watch::Sender<State>,
    work: Mutex<Work>,
    /// Tells the refresh that an upload brought a newer profile than it will.
    pub(super) uploaded: Notify,
}

impl Shared {
    pub(super) fn new(ports: Ports) -> Self {
        let work = Work::default();
        let first = joined(&ports, &work);
        Self {
            ports,
            state: watch::Sender::new(first),
            work: Mutex::new(work),
            uploaded: Notify::new(),
        }
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the record and shows what follows from it.
    pub(super) fn update(&self, change: impl FnOnce(&mut Work)) {
        change(&mut self.work());
        self.publish();
    }

    /// Joins the state again from what is true now. The join runs under the lock of the state,
    /// so an older one never replaces a newer one.
    pub(super) fn publish(&self) {
        self.state
            .send_if_modified(|current| replace(current, joined(&self.ports, &self.work())));
    }

    pub(super) fn state(&self) -> State {
        self.publish();
        self.state.borrow().clone()
    }

    pub(super) fn watch(&self) -> watch::Receiver<State> {
        self.publish();
        self.state.subscribe()
    }
}

fn joined(ports: &Ports, work: &Work) -> State {
    let user = ports.users.current();
    let user = user.as_ref();
    State::of(user, &ports.profiles.current(), &work.activity(user))
}

/// Sets `current` and says whether that changed it, so an equal state wakes no watcher.
fn replace(current: &mut State, next: State) -> bool {
    let changed = *current != next;
    *current = next;
    changed
}

/// An upload to run.
struct Job {
    upload: UploadId,
    kind: ImageKind,
    path: PathBuf,
    user: UserId,
    session: Watcher<Option<UserId>>,
}

/// Starts an upload for the user of the session, unless one of the kind runs.
pub(super) fn upload(
    shared: &Arc<Shared>,
    (kind, path): (ImageKind, PathBuf),
    runtime: &Handle,
) -> Admission {
    // Made before the user is read, so no change between the two is missed.
    let session = shared.ports.users.watch();
    let Some(user) = session.current() else {
        return Admission::Ignored;
    };
    let mut work = shared.work();
    let Some(upload) = work.admit(kind, &user) else {
        return Admission::Ignored;
    };
    let job = Job {
        upload,
        kind,
        path,
        user: user.clone(),
        session,
    };
    // Its end waits for the lock held here, so the flight is in the record by then.
    let task = runtime.spawn(run(Arc::clone(shared), job)).abort_handle();
    work.start(Flight {
        upload,
        kind,
        user,
        task,
    });
    drop(work);
    shared.publish();
    Admission::Started(upload)
}

async fn run(shared: Arc<Shared>, mut job: Job) {
    let ended = send(shared.ports.profiles.as_ref(), &mut job).await;
    if ended.is_ok() {
        shared.uploaded.notify_waiters();
    }
    let reason = ended.err().and_then(FailureReason::of);
    let kind = job.kind;
    let failure = reason.map(|reason| Failure { kind, reason });
    shared.update(|work| work.end(job.upload, failure));
}

/// The user of the session is checked first at every step, so an image picked by one user is
/// not sent for the next, who may sign in while the file is read.
async fn send(profiles: &dyn Profiles, job: &mut Job) -> Result<(), UploadError> {
    tokio::select! {
        biased;
        () = departed(&mut job.session, &job.user) => Err(UploadError::SignedOut),
        ended = profiles.upload(job.kind, &job.path) => ended,
    }
}

/// Waits until the session names someone other than `user`, or nobody.
async fn departed(session: &mut Watcher<Option<UserId>>, user: &UserId) {
    let mut now = session.current();
    while now.as_ref() == Some(user) {
        now = next_of(session).await;
    }
}

/// The next value of a watcher; when its source is gone it waits for ever, so the task is ended
/// by the screen and does not spin.
pub(super) async fn next_of<T: Send>(watcher: &mut Watcher<T>) -> T {
    match watcher.changed().await {
        Some(value) => value,
        None => std::future::pending().await,
    }
}
