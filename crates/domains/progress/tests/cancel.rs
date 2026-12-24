//! The scope of an operation and its cancel, over the real session and client with a response
//! the server holds.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::{ADA, BOB, chapter, chapter_ref, image, user};
use gatuno_core::{ServerAddress, UserId};
use gatuno_http::{Config, Http};
use gatuno_progress::{Cancelled, Operation, Progress, UserKey, WriteError};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::Migrations;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, in_memory_store};

/// How long the server holds the response.
const HELD: Duration = Duration::from_millis(700);
/// A moment after the operation started.
const SOON: Duration = Duration::from_millis(100);

struct World {
    _server: HttpMock,
    session: Arc<Session>,
    http: Http,
    progress: Progress,
    address: ServerAddress,
}

fn signed_in(address: &ServerAddress) -> Arc<Session> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(ADA).unwrap(),
        roles: Vec::new(),
        expires_at: u64::MAX,
    };
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
    Arc::new(session.unwrap())
}

async fn world() -> World {
    let server = HttpMock::start().await;
    let held = ResponseTemplate::new(200).set_delay(HELD);
    let stub = Mock::given(method("GET")).and(path("/held"));
    stub.respond_with(held).mount(server.server()).await;
    let address = ServerAddress::new(&server.uri()).unwrap();
    let session = signed_in(&address);
    let config = Config::new(Arc::clone(&session), Some(address.clone()), "device-1");
    let database = Arc::new(in_memory_store(&[Progress::set()]).unwrap());
    World {
        _server: server,
        http: Http::build(config).unwrap(),
        progress: Progress::build(database, Arc::clone(&session)),
        session,
        address,
    }
}

fn bob_credentials(address: &ServerAddress) -> Credentials {
    let payload = serde_json::json!({ "sub": BOB, "roles": [], "exp": u64::MAX });
    let part = |value: &serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let header = part(&serde_json::json!({ "alg": "none" }));
    let access = Token::new(format!("{header}.{}.sig", part(&payload)));
    Credentials::new(address.origin().clone(), access, Token::new("refresh"))
}

impl World {
    /// The operation: waits for the held response, then saves, whatever the response was.
    async fn work(&self, operation: &Operation) -> Result<(), WriteError> {
        drop(self.http.get("/held").send().await);
        operation.save(&image((1, 10, 5))).map(drop)
    }

    /// Signs the first user out (step 2 of the sequence) and a second one in.
    fn switch_to_bob(&self) {
        drop(self.session.detach());
        let credentials = bob_credentials(&self.address);
        self.session.store_sign_in(credentials).unwrap();
    }

    fn stored(&self, key: &UserKey) -> bool {
        self.progress.progress(key, &chapter(1)).unwrap().is_some()
    }

    /// Runs the operation while `interfere` runs after a moment.
    async fn during<T>(
        &self,
        operation: &Operation,
        interfere: impl FnOnce() -> T,
    ) -> (T, Outcome) {
        let after_a_moment = after(SOON, interfere);
        tokio::join!(after_a_moment, operation.run(self.work(operation)))
    }
}

async fn after<T>(delay: Duration, then: impl FnOnce() -> T) -> T {
    tokio::time::sleep(delay).await;
    then()
}

type Outcome = Result<Result<(), WriteError>, Cancelled>;

macro_rules! scenario {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            block_on($body()).unwrap();
        }
    };
}

scenario!(a_sign_out_while_held_stores_nothing, sign_out_while_held);
scenario!(a_cancel_while_held_returns_at_once, cancel_returns_at_once);
scenario!(a_cancel_while_held_stores_nothing, cancel_stores_nothing);
scenario!(
    a_cancelled_operation_refuses_a_write,
    cancelled_refuses_write
);
scenario!(a_stale_save_stores_nothing, stale_save);
scenario!(a_stale_mark_stores_nothing, stale_mark);
scenario!(a_guest_has_a_scope_of_their_own, guest_scope);
scenario!(
    a_second_user_outlives_the_first_cancel,
    second_user_outlives
);
scenario!(a_second_user_writes_their_own_rows, second_user_rows);
scenario!(
    a_later_operation_of_a_cancelled_scope_starts_afresh,
    starts_afresh
);

async fn sign_out_while_held() {
    let world = world().await;
    let operation = world.progress.begin();
    let ((), done) = world
        .during(&operation, || drop(world.session.detach()))
        .await;
    assert_eq!(done, Ok(Err(WriteError::Stale)));
    assert!(!world.stored(&user(ADA)));
    assert!(!world.stored(&UserKey::Guest));
}

async fn cancel_returns_at_once() {
    let world = world().await;
    let operation = world.progress.begin();
    let started = Instant::now();
    let (waited, done) = world
        .during(&operation, || {
            let before = Instant::now();
            world.progress.cancel(operation.scope());
            before.elapsed()
        })
        .await;
    assert!(waited < SOON, "the cancel waited {waited:?}");
    assert_eq!(done, Err(Cancelled));
    assert!(
        started.elapsed() < HELD,
        "the operation waited for the response"
    );
}

async fn cancel_stores_nothing() {
    let world = world().await;
    let operation = world.progress.begin();
    let ((), _) = world
        .during(&operation, || world.progress.cancel(operation.scope()))
        .await;
    // The response is released after this point and finds nothing to write.
    tokio::time::sleep(HELD).await;
    assert!(!world.stored(&user(ADA)));
}

async fn cancelled_refuses_write() {
    let world = world().await;
    let operation = world.progress.begin();
    world.progress.cancel(operation.scope());
    assert!(operation.is_cancelled());
    assert_eq!(
        operation.save(&image((1, 10, 5))),
        Err(WriteError::Cancelled)
    );
    assert_eq!(
        operation.mark_read(&chapter_ref(1, 1)),
        Err(WriteError::Cancelled)
    );
    assert!(!world.stored(&user(ADA)));
}

async fn stale_save() {
    let world = world().await;
    let scope = world.progress.scope();
    assert_eq!(scope.user(), &user(ADA));
    world.progress.save(&scope, &image((1, 10, 5))).unwrap();
    drop(world.session.detach());
    let stale = world.progress.save(&scope, &image((1, 10, 9)));
    assert_eq!(stale, Err(WriteError::Stale));
    let row = world
        .progress
        .progress(&user(ADA), &chapter(1))
        .unwrap()
        .unwrap();
    assert_eq!((row.page, row.revision), (5, 1));
}

async fn stale_mark() {
    let world = world().await;
    let scope = world.progress.scope();
    drop(world.session.detach());
    let stale = world.progress.mark_read(&scope, &chapter_ref(1, 1));
    assert_eq!(stale, Err(WriteError::Stale));
    assert_eq!(
        world.progress.read_mark(&user(ADA), &chapter(1)).unwrap(),
        None
    );
}

async fn guest_scope() {
    let world = world().await;
    let before = world.progress.scope();
    drop(world.session.detach());
    let guest = world.progress.scope();
    assert_eq!(guest.user(), &UserKey::Guest);
    assert!(guest.generation() > before.generation());
    assert!(world.progress.save(&guest, &image((1, 10, 1))).is_ok());
    assert!(world.stored(&UserKey::Guest));
}

async fn second_user_outlives() {
    let world = world().await;
    let first = world.progress.begin();
    world.switch_to_bob();
    let second = world.progress.begin();
    assert_ne!(first.scope(), second.scope());
    let cancel = after(SOON, || world.progress.cancel(first.scope()));
    let both = async {
        tokio::join!(
            first.run(world.work(&first)),
            second.run(world.work(&second))
        )
    };
    let ((), (stopped, kept)) = tokio::join!(cancel, both);
    assert_eq!(stopped, Err(Cancelled));
    assert!(matches!(kept, Ok(Ok(()))));
    assert!(first.is_cancelled() && !second.is_cancelled());
}

async fn second_user_rows() {
    let world = world().await;
    world.switch_to_bob();
    let operation = world.progress.begin();
    assert_eq!(operation.scope().user(), &user(BOB));
    operation.save(&image((1, 10, 5))).unwrap();
    assert!(world.stored(&user(BOB)));
    assert!(!world.stored(&user(ADA)));
}

async fn starts_afresh() {
    let world = world().await;
    let ours = world.progress.begin();
    let also = world.progress.begin();
    world.progress.cancel(ours.scope());
    assert!(ours.is_cancelled() && also.is_cancelled());
    let later = world.progress.begin();
    drop(ours);
    drop(also);
    assert!(!later.is_cancelled());
    assert!(later.save(&image((1, 10, 2))).is_ok());
}
