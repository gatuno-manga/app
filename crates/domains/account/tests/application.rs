//! The application layer over scripted ports: what the real session and client cannot be made
//! to do on cue. A fetch that is still running at a sign-out, one fetch for each change to
//! signed in, and a result that the session has left behind when it arrives (`USER-C5`,
//! `USER-C6`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_account::application::Ports;
use gatuno_account::domain::{
    FileRead, FileUnreadable, Identity, IdentityChanges, ImageFiles, PortFuture, ProfileRepository,
    Stored, Upload,
};
use gatuno_account::{
    Account, CacheError, Loaded, Origin, Profile, ProfileState, RefreshError, UploadError,
};
use gatuno_core::{Generation, RequestScope, UserId};
use gatuno_testkit::block_on;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};

use common::{ANA, BRUNO, ana, shows, signed_in, within};

fn scope(generation: u64, user: Option<&str>) -> RequestScope {
    let user = user.map(|text| UserId::new(text).expect("id"));
    RequestScope::new(Generation::new(generation), user)
}

/// A session the test moves by hand.
#[derive(Debug)]
struct Scripted {
    scope: Mutex<RequestScope>,
    changed: watch::Sender<u64>,
}

impl Scripted {
    fn at(start: RequestScope) -> Arc<Self> {
        Arc::new(Self {
            scope: Mutex::new(start),
            changed: watch::Sender::new(0),
        })
    }

    /// Moves the session and tells the watchers, as a sign-in or a sign-out does.
    fn becomes(&self, next: RequestScope) {
        *self.scope.lock().unwrap_or_else(PoisonError::into_inner) = next;
        self.changed
            .send_modify(|count| *count = count.wrapping_add(1));
    }
}

impl Identity for Scripted {
    fn scope(&self) -> RequestScope {
        let scope = self.scope.lock().unwrap_or_else(PoisonError::into_inner);
        scope.clone()
    }

    fn changes(&self) -> Box<dyn IdentityChanges> {
        Box::new(Changes(self.changed.subscribe()))
    }
}

#[derive(Debug)]
struct Changes(watch::Receiver<u64>);

async fn next_of(changes: &mut watch::Receiver<u64>) -> Option<()> {
    changes.changed().await.ok()
}

impl IdentityChanges for Changes {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(next_of(&mut self.0))
    }
}

/// What the scripted server does with a fetch.
#[derive(Debug, Clone)]
enum Answer {
    /// Never answers.
    Silence,
    /// Answers this profile.
    Profile(Profile),
    /// The session moves to this scope while the request runs; then the profile is answered.
    Late(RequestScope, Profile),
}

/// Tells the test when a fetch that never answers is dropped.
#[derive(Debug)]
struct Flight(mpsc::UnboundedSender<Event>);

impl Drop for Flight {
    fn drop(&mut self) {
        self.0.send(Event::Stopped).ok();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Started,
    Stopped,
}

/// A server and a cache that hold nothing and answer what the test scripts: the answers of
/// `first`, one for each fetch in order, then `then` for every later one.
#[derive(Debug)]
struct Server {
    first: Mutex<VecDeque<Answer>>,
    then: Answer,
    session: Arc<Scripted>,
    events: mpsc::UnboundedSender<Event>,
}

impl Server {
    fn next_answer(&self) -> Answer {
        let mut first = self.first.lock().unwrap_or_else(PoisonError::into_inner);
        first.pop_front().unwrap_or_else(|| self.then.clone())
    }
}

async fn answer_of(server: &Server) -> Result<Loaded, RefreshError> {
    let answer = server.next_answer();
    server.events.send(Event::Started).ok();
    let flight = Flight(server.events.clone());
    let profile = match &answer {
        Answer::Silence => std::future::pending().await,
        Answer::Profile(profile) => profile.clone(),
        Answer::Late(next, profile) => late(server, next, profile),
    };
    // A fetch that answered was not stopped.
    std::mem::forget(flight);
    let origin = Origin::Server;
    Ok(Loaded { profile, origin })
}

fn late(server: &Server, next: &RequestScope, profile: &Profile) -> Profile {
    server.session.becomes(next.clone());
    profile.clone()
}

impl ProfileRepository for Server {
    fn cached(&self, _user: &UserId) -> Result<Option<Profile>, CacheError> {
        Ok(None)
    }

    fn refresh<'port>(
        &'port self,
        _scope: &'port RequestScope,
    ) -> PortFuture<'port, Result<Loaded, RefreshError>> {
        Box::pin(answer_of(self))
    }

    fn upload<'port>(
        &'port self,
        _scope: &'port RequestScope,
        _upload: Upload,
    ) -> PortFuture<'port, Result<Profile, UploadError>> {
        Box::pin(std::future::ready(Err(UploadError::Unknown)))
    }

    fn store(&self, _scope: &RequestScope, _profile: &Profile) -> Result<Stored, CacheError> {
        Ok(Stored::Written)
    }

    fn forget(&self, _user: &UserId) -> Result<(), CacheError> {
        Ok(())
    }

    fn clear(&self) -> Result<(), CacheError> {
        Ok(())
    }
}

#[derive(Debug)]
struct NoFiles;

impl ImageFiles for NoFiles {
    fn read<'port>(
        &'port self,
        _path: &'port Path,
        _limit: u64,
    ) -> PortFuture<'port, Result<FileRead, FileUnreadable>> {
        Box::pin(std::future::ready(Err(FileUnreadable)))
    }
}

/// The account object over a scripted session and server, and the events of the fetches.
struct Rig {
    account: Account,
    session: Arc<Scripted>,
    events: mpsc::UnboundedReceiver<Event>,
}

fn rig(start: RequestScope, first: Vec<Answer>, then: Answer) -> Rig {
    let session = Scripted::at(start);
    let (told, events) = mpsc::unbounded_channel();
    let server = Server {
        first: Mutex::new(first.into()),
        then,
        session: Arc::clone(&session),
        events: told,
    };
    let ports = Ports {
        identity: Arc::<Scripted>::clone(&session),
        profiles: Arc::new(server),
        files: Arc::new(NoFiles),
    };
    Rig {
        account: Account::start(ports, &Handle::current()),
        session,
        events,
    }
}

/// The next event of a fetch, or `None` when none comes.
async fn next_event(rig: &mut Rig) -> Option<Event> {
    within(rig.events.recv()).await.flatten()
}

/// The events of a fetch that never answers around a sign-out, and whether the guest shows
/// while that fetch has still not answered.
async fn a_sign_out_with_a_fetch_running() -> (Vec<Option<Event>>, bool) {
    let mut rig = rig(scope(1, Some(ANA)), Vec::new(), Answer::Silence);
    let started = next_event(&mut rig).await;
    rig.session.becomes(scope(2, None));
    let guest = shows(&rig.account, &ProfileState::Guest).await;
    (vec![started, next_event(&mut rig).await], guest)
}

#[test]
fn a_sign_out_stops_the_fetch_of_the_sign_in_and_does_not_wait_for_it() {
    let seen = block_on(a_sign_out_with_a_fetch_running()).expect("runtime");
    let events = vec![Some(Event::Started), Some(Event::Stopped)];
    assert_eq!(seen, (events, true));
}

/// The fetches started by: a start as a guest, a sign-in, a sign-out, a second sign-in of the
/// same user, and a change that leaves the user signed in.
async fn fetches_per_change() -> (Vec<Option<Event>>, bool, bool) {
    let mut rig = rig(scope(1, None), Vec::new(), Answer::Profile(ana()));
    rig.session.becomes(scope(1, Some(ANA)));
    let first = next_event(&mut rig).await;
    let shown = shows(&rig.account, &signed_in(ANA, Some(ana()))).await;
    rig.session.becomes(scope(2, None));
    let guest = shows(&rig.account, &ProfileState::Guest).await;
    rig.session.becomes(scope(2, Some(ANA)));
    let second = next_event(&mut rig).await;
    rig.session.becomes(scope(2, Some(ANA)));
    let third = next_event(&mut rig).await;
    let idle = rig.events.try_recv().is_err();
    (vec![first, second, third], shown && guest, idle)
}

#[test]
fn each_change_to_signed_in_starts_one_fetch_and_a_sign_out_starts_none() {
    let seen = block_on(fetches_per_change()).expect("runtime");
    assert_eq!(seen, (vec![Some(Event::Started); 3], true, true));
}

/// What a refresh answers when the session moves to `moved` while the request runs and the
/// server then answers `profile`, and whether `after` shows.
async fn left_behind(
    moved: RequestScope,
    profile: Profile,
    after: ProfileState,
) -> (Option<RefreshError>, bool) {
    // The fetch of the start gets no answer; the refresh of the test gets the late one.
    let script = vec![Answer::Silence, Answer::Late(moved, profile)];
    let mut rig = rig(scope(1, Some(ANA)), script, Answer::Silence);
    let started = next_event(&mut rig).await == Some(Event::Started);
    // Bounded, so that a refresh that is never answered fails the test instead of hanging it.
    let refreshed = within(rig.account.refresh()).await;
    let refused = refreshed.and_then(Result::err);
    (refused, started && shows(&rig.account, &after).await)
}

#[test]
fn a_result_that_arrives_after_a_sign_out_is_not_shown() {
    let seen = block_on(left_behind(scope(2, None), ana(), ProfileState::Guest));
    assert_eq!(
        seen.expect("runtime"),
        (Some(RefreshError::SignedOut), true)
    );
}

#[test]
fn a_result_for_an_older_generation_of_the_same_user_is_not_shown() {
    let again = scope(2, Some(ANA));
    let seen = block_on(left_behind(again, ana(), signed_in(ANA, None)));
    assert_eq!(
        seen.expect("runtime"),
        (Some(RefreshError::SignedOut), true)
    );
}

#[test]
fn a_result_for_another_user_is_not_shown() {
    let other = scope(2, Some(BRUNO));
    let seen = block_on(left_behind(other, ana(), signed_in(BRUNO, None)));
    assert_eq!(
        seen.expect("runtime"),
        (Some(RefreshError::SignedOut), true)
    );
}
