//! `open(destination)`, the signed-in answer, the start destination and the signed-out value
//! (#551): the real `gatuno-session` and `gatuno-preferences` over the fake secret store and the
//! bootstrap file on a temporary directory. No fake of a capability crate.

#![cfg(test)]

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gatuno_app::bootstrap::{BootstrapFile, Keep, Landing, entry};
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::destinations::{BrowseSort, Destination, LaunchFocus, LaunchIntent, ReturnTarget};
use gatuno_app::navigation::{
    Cover, CoverBasis, Navigation, NavigationState, ServerChange, SignedInAnswer, Standing,
    StartDestination, StartInputs,
};
use gatuno_core::{BookId, ChapterId, DeviceId, ServerAddress, ServerOrigin, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_preferences::{LockMode, LockState};
use gatuno_session::{
    Clock, Credentials, Owner, RefreshOutcome, RefreshPort, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, block_on};
use tempfile::{TempDir, tempdir};

const CANDIDATE: &str = "123e4567-e89b-12d3-a456-426614174000";
const BOOK: &str = "223e4567-e89b-12d3-a456-426614174000";
const CHAPTER: &str = "323e4567-e89b-12d3-a456-426614174000";
const ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMH0.sig";
const SERVER: &str = "https://gatuno.example";
const WAIT: Duration = Duration::from_secs(5);

/// Whether the file holds a server address.
#[derive(Clone, Copy, Debug)]
enum Disk {
    NoServer,
    Server,
}

/// Who holds the session.
#[derive(Clone, Copy, Debug)]
enum Who {
    Guest,
    User,
}

/// What the lock value reads at start.
#[derive(Clone, Copy, Debug)]
enum Lock {
    Off,
    Enabled,
    Unreadable,
}

/// Whether "sign-in closed" was called.
#[derive(Clone, Copy, Debug)]
enum Close {
    Kept,
    Closed,
}

const LANDINGS: [Landing; 3] = [Landing::None, Landing::Home, Landing::SignIn];
const WHOS: [Who; 2] = [Who::Guest, Who::User];
const CLOSES: [Close; 2] = [Close::Kept, Close::Closed];
const DISKS: [Disk; 2] = [Disk::NoServer, Disk::Server];
const LOCKS: [Lock; 3] = [Lock::Off, Lock::Enabled, Lock::Unreadable];

fn run(scenario: impl Future<Output = ()>) {
    block_on(scenario).expect("runtime");
}

/// Runs `scenario` inside the runtime the object spawns its task on.
fn inside(scenario: fn()) {
    block_on(async move { scenario() }).expect("runtime");
}

fn product<A: Copy, B: Copy>(left: &[A], right: &[B]) -> Vec<(A, B)> {
    let mut all = Vec::new();
    for one in left {
        all.extend(right.iter().map(|other| (*one, *other)));
    }
    all
}

fn origin() -> ServerOrigin {
    ServerOrigin::new(SERVER).expect("origin")
}

#[derive(Debug)]
struct Refusing;

#[async_trait::async_trait]
impl RefreshPort for Refusing {
    async fn refresh(&self, _: &ServerOrigin, _: &Token) -> RefreshOutcome {
        RefreshOutcome::Refused
    }
}

#[derive(Debug)]
struct Stopped;

impl Clock for Stopped {
    fn now_secs(&self) -> u64 {
        0
    }
}

fn session(who: Who) -> Arc<Session> {
    let auth = match who {
        Who::Guest => TestAuth::SignedOut,
        Who::User => TestAuth::SignedIn {
            user_id: UserId::new(CANDIDATE).expect("user"),
            roles: Vec::new(),
            expires_at: 4_000_000_000,
        },
    };
    let wiring = TestWiring::new(origin(), Arc::new(Refusing), Arc::new(Stopped));
    let store = Arc::new(FakeSecretStore::new());
    Arc::new(Session::with_refresh(store, &auth, wiring).expect("session"))
}

/// Signs in by storing a token, as the sign-in feature does.
fn store_token(session: &Session) {
    let credentials = Credentials::new(origin(), Token::new(ACCESS), Token::new("refresh"));
    session.store_sign_in(credentials).expect("stored");
}

/// The lock value the settings read at start, from a store the test sets up.
fn lock_state(lock: Lock, dir: &Path) -> LockState {
    let secrets = Arc::new(FakeSecretStore::new());
    let settings = gatuno_preferences::open(dir.join("settings.json"), secrets.clone());
    match lock {
        Lock::Off => settings.set_lock_mode(LockMode::Disabled).expect("off"),
        Lock::Enabled => settings.set_lock_mode(LockMode::Enabled).expect("on"),
        Lock::Unreadable => secrets.invalidate(Owner::Preferences),
    }
    settings.refresh_lock().state()
}

fn device_start() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Background,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

fn config_in(dir: &Path) -> Config {
    let other = |name: &str| dir.join(name);
    Config {
        bootstrap_dir: BootstrapDir::new(dir),
        settings_file: SettingsFile::new(other("settings.json")),
        store_dir: StoreDir::new(other("store")),
        cover_dir: CoverDir::new(other("covers")),
        page_cache_dir: PageCacheDir::new(other("pages")),
        download_dir: DownloadDir::new(other("downloads")),
        log_dir: LogDir::new(other("logs")),
        store_trash: TrashDir::new(other("store.trash")),
        cover_trash: TrashDir::new(other("covers.trash")),
        page_cache_trash: TrashDir::new(other("pages.trash")),
        download_trash: TrashDir::new(other("downloads.trash")),
        log_trash: TrashDir::new(other("logs.trash")),
        device_id_candidate: DeviceId::new(CANDIDATE).expect("candidate"),
        secret_store: Arc::new(FakeSecretStore::new()),
        biometric_prompt: Arc::new(FakeBiometricPrompt::new()),
        device_start: device_start(),
    }
}

fn write_file(config: &Config, disk: Disk, landing: Landing) {
    let address = match disk {
        Disk::NoServer => None,
        Disk::Server => ServerAddress::new(SERVER).ok(),
    };
    let written = BootstrapFile::new(config).update(|state| {
        state.server = address;
        state.landing = landing;
        Keep::Changed(())
    });
    written.expect("written");
}

/// A temporary directory with the bootstrap file written and read back through the entry, as
/// the start does.
struct Fixture {
    dir: TempDir,
    config: Config,
    inputs: StartInputs,
}

impl Fixture {
    fn new(disk: Disk, landing: Landing) -> Self {
        let dir = tempdir().expect("dir");
        let config = config_in(dir.path());
        write_file(&config, disk, landing);
        let found = entry(&config).expect("entry");
        let inputs = StartInputs {
            server: found.server,
            landing: found.landing,
            lock: LockState::Disabled,
        };
        Self {
            dir,
            config,
            inputs,
        }
    }

    fn locked(mut self, lock: Lock) -> Self {
        self.inputs.lock = lock_state(lock, self.dir.path());
        self
    }

    fn navigation(&self, session: &Session) -> Navigation {
        let runtime = tokio::runtime::Handle::current();
        Navigation::start(&runtime, session.auth_state(), &self.inputs)
    }
}

fn sign_in(return_to: Option<ReturnTarget>) -> Destination {
    Destination::SignIn { return_to }
}

fn book() -> BookId {
    BookId::new(BOOK).expect("book")
}

/// What `open` answers for `asked`.
struct Row {
    asked: Destination,
    guest: Destination,
    user: Destination,
}

fn same(destination: Destination) -> Row {
    Row {
        asked: destination.clone(),
        guest: destination.clone(),
        user: destination,
    }
}

fn gated(destination: Destination, target: ReturnTarget) -> Row {
    Row {
        asked: destination.clone(),
        guest: sign_in(Some(target)),
        user: destination,
    }
}

fn answered(asked: Destination, answer: Destination) -> Row {
    Row {
        asked,
        guest: answer.clone(),
        user: answer,
    }
}

fn open_rows() -> Vec<Row> {
    let launch = LaunchIntent {
        focus: Some(LaunchFocus::Search),
        sort: Some(BrowseSort::TitleAscending),
    };
    let reader = Destination::Reader {
        chapter_id: ChapterId::new(CHAPTER).expect("chapter"),
        page: Some(3),
    };
    vec![
        same(Destination::Home),
        same(Destination::Library),
        same(Destination::Browse { launch }),
        same(Destination::BookDetails { book_id: book() }),
        same(reader),
        same(sign_in(None)),
        same(Destination::SignUp { return_to: None }),
        same(Destination::MfaChallenge { return_to: None }),
        same(Destination::SettingsHub),
        same(Destination::Appearance),
        same(Destination::Reading),
        same(Destination::DownloadRules),
        same(Destination::AppLock),
        same(Destination::About),
        same(Destination::Failure),
    ]
}

fn gated_rows() -> Vec<Row> {
    vec![
        gated(Destination::MfaSettings, ReturnTarget::MfaSettings),
        gated(Destination::Profile, ReturnTarget::Profile),
        gated(Destination::RequestsList, ReturnTarget::RequestsList),
        gated(Destination::RequestForm, ReturnTarget::RequestForm),
        // Marked as one that cannot be shown.
        answered(Destination::Certificates, Destination::Failure),
        // A server is saved: welcome is never answered.
        answered(Destination::Welcome, Destination::Home),
    ]
}

fn every_destination_for_every_auth_state() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let (guest, user) = (session(Who::Guest), session(Who::User));
    let (for_guest, for_user) = (fixture.navigation(&guest), fixture.navigation(&user));
    for row in open_rows().into_iter().chain(gated_rows()) {
        assert_eq!(
            for_guest.open(&row.asked),
            row.guest,
            "guest {:?}",
            row.asked
        );
        assert_eq!(for_user.open(&row.asked), row.user, "user {:?}", row.asked);
    }
}

#[test]
fn open_answers_every_destination_for_every_auth_state() {
    inside(every_destination_for_every_auth_state);
}

fn guest_signs_in_and_the_profile_opens() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let guest = session(Who::Guest);
    let navigation = fixture.navigation(&guest);
    let asked = Destination::Profile;
    assert_eq!(
        navigation.open(&asked),
        sign_in(Some(ReturnTarget::Profile))
    );
    store_token(&guest);
    assert_eq!(navigation.open(&asked), Destination::Profile);
}

#[test]
fn a_guest_gets_sign_in_for_the_profile_and_the_profile_once_signed_in() {
    inside(guest_signs_in_and_the_profile_opens);
}

fn welcome_before_and_after_set_up() {
    let fixture = Fixture::new(Disk::NoServer, Landing::None);
    let guest = session(Who::Guest);
    let navigation = fixture.navigation(&guest);
    assert_eq!(navigation.open(&Destination::Welcome), Destination::Welcome);
    navigation.server_saved();
    assert_eq!(navigation.open(&Destination::Welcome), Destination::Home);
}

#[test]
fn open_answers_welcome_while_no_server_is_saved_and_never_after_set_up() {
    inside(welcome_before_and_after_set_up);
}

/// The object is built from the auth state alone: no client, no database and no server is
/// reachable from it, and the answer is the same.
fn open_with_nothing_reachable() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let guest = session(Who::Guest);
    let navigation = fixture.navigation(&guest);
    assert_eq!(navigation.open(&Destination::Library), Destination::Library);
}

#[test]
fn open_answers_with_the_server_unreachable() {
    inside(open_with_nothing_reachable);
}

fn signed_in_without_a_target() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let user = session(Who::User);
    let answer = fixture.navigation(&user).signed_in(None);
    assert_eq!(answer, SignedInAnswer::CloseAuthentication);
}

#[test]
fn signed_in_without_a_target_closes_the_authentication_screens() {
    inside(signed_in_without_a_target);
}

fn signed_in_with_targets() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let user = session(Who::User);
    let navigation = fixture.navigation(&user);
    let book_id = book();
    let targets = [
        (ReturnTarget::Profile, Destination::Profile),
        (ReturnTarget::RequestsList, Destination::RequestsList),
        (
            ReturnTarget::BookDetails {
                book_id: book_id.clone(),
            },
            Destination::BookDetails { book_id },
        ),
    ];
    for (target, destination) in targets {
        let answer = navigation.signed_in(Some(&target));
        assert_eq!(
            answer,
            SignedInAnswer::ReplaceAuthenticationWith { destination }
        );
    }
}

#[test]
fn signed_in_with_a_target_replaces_the_authentication_screens_with_it() {
    inside(signed_in_with_targets);
}

fn start_of(landing: Landing, who: Who, close: Close) -> StartDestination {
    let fixture = Fixture::new(Disk::Server, landing);
    let held = session(who);
    let navigation = fixture.navigation(&held);
    match close {
        Close::Kept => {}
        Close::Closed => navigation.sign_in_closed(),
    }
    navigation.state().current().start
}

fn start_over_landing_auth_and_closed() {
    let cases = product(&product(&LANDINGS, &WHOS), &CLOSES);
    for ((landing, who), close) in cases {
        let expected = match (landing, who, close) {
            (Landing::SignIn, Who::Guest, Close::Kept) => StartDestination::HomeWithSignIn,
            _ => StartDestination::Home,
        };
        let start = start_of(landing, who, close);
        assert_eq!(start, expected, "{landing:?}, {who:?}, {close:?}");
    }
}

#[test]
fn start_destination_over_landing_auth_and_closed() {
    inside(start_over_landing_auth_and_closed);
}

fn expected_start(disk: Disk, landing: Landing, who: Who) -> StartDestination {
    match (disk, landing, who) {
        (Disk::NoServer, ..) => StartDestination::Welcome,
        (Disk::Server, Landing::SignIn, Who::Guest) => StartDestination::HomeWithSignIn,
        (Disk::Server, ..) => StartDestination::Home,
    }
}

fn expected_cover(lock: Lock) -> Cover {
    match lock {
        Lock::Off => Cover::Clear,
        Lock::Enabled | Lock::Unreadable => Cover::Locked,
    }
}

fn expected_basis(lock: Lock) -> CoverBasis {
    match lock {
        Lock::Off => CoverBasis::LockOff,
        Lock::Enabled | Lock::Unreadable => CoverBasis::Unsettled,
    }
}

fn expected_standing(who: Who) -> Standing {
    match who {
        Who::User => Standing::SignedIn,
        Who::Guest => Standing::SignedOut {
            landing: Destination::SettingsHub,
        },
    }
}

fn state_of((disk, lock): (Disk, Lock), (who, landing): (Who, Landing)) -> NavigationState {
    let fixture = Fixture::new(disk, landing).locked(lock);
    let held = session(who);
    fixture.navigation(&held).state().current()
}

fn state_over_server_lock_auth_and_landing() {
    let first = product(&DISKS, &LOCKS);
    let second = product(&WHOS, &LANDINGS);
    for ((disk, lock), (who, landing)) in product(&first, &second) {
        let expected = NavigationState {
            start: expected_start(disk, landing, who),
            cover: expected_cover(lock),
            cover_basis: expected_basis(lock),
            standing: expected_standing(who),
            server_change: ServerChange::Idle,
        };
        let state = state_of((disk, lock), (who, landing));
        assert_eq!(state, expected, "{disk:?}, {lock:?}, {who:?}, {landing:?}");
    }
}

#[test]
fn the_state_over_server_lock_auth_and_landing() {
    inside(state_over_server_lock_auth_and_landing);
}

fn open_under_the_cover() {
    let fixture = Fixture::new(Disk::Server, Landing::None).locked(Lock::Enabled);
    let guest = session(Who::Guest);
    let navigation = fixture.navigation(&guest);
    assert_eq!(navigation.state().current().cover, Cover::Locked);
    let answer = navigation.open(&Destination::RequestForm);
    assert_eq!(answer, sign_in(Some(ReturnTarget::RequestForm)));
    navigation.set_cover(Cover::Clear, CoverBasis::Unsettled);
    assert_eq!(navigation.state().current().cover, Cover::Clear);
}

#[test]
fn open_keeps_answering_under_the_locked_cover() {
    inside(open_under_the_cover);
}

async fn welcome_to_home() {
    let fixture = Fixture::new(Disk::NoServer, Landing::None);
    let guest = session(Who::Guest);
    let navigation = fixture.navigation(&guest);
    let mut watch = navigation.state();
    assert_eq!(watch.current().start, StartDestination::Welcome);
    navigation.server_saved();
    let next = tokio::time::timeout(WAIT, watch.changed()).await;
    assert_eq!(
        next.expect("in time").map(|state| state.start),
        Some(StartDestination::Home)
    );
}

#[test]
fn first_set_up_changes_welcome_to_home() {
    run(welcome_to_home());
}

async fn sign_in_above_home_until_signed_in() {
    let fixture = Fixture::new(Disk::Server, Landing::SignIn);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    let mut watch = navigation.state();
    assert_eq!(watch.current().start, StartDestination::HomeWithSignIn);
    store_token(&held);
    let next = tokio::time::timeout(WAIT, watch.changed()).await;
    assert_eq!(
        next.expect("in time").map(|state| state.start),
        Some(StartDestination::Home)
    );
    held.detach();
    let state = navigation.state().current();
    assert_eq!(state.start, StartDestination::Home);
    assert_eq!(state.standing, expected_standing(Who::Guest));
}

#[test]
fn a_sign_in_changes_the_start_to_home_and_it_never_returns_after_a_sign_out() {
    run(sign_in_above_home_until_signed_in());
}

fn sign_in_closed_once() {
    let fixture = Fixture::new(Disk::Server, Landing::SignIn);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    assert_eq!(
        navigation.state().current().start,
        StartDestination::HomeWithSignIn
    );
    navigation.sign_in_closed();
    navigation.sign_in_closed();
    assert_eq!(navigation.state().current().start, StartDestination::Home);
    store_token(&held);
    held.detach();
    assert_eq!(navigation.state().current().start, StartDestination::Home);
}

#[test]
fn sign_in_closed_changes_the_value_and_it_never_returns() {
    inside(sign_in_closed_once);
}

fn sign_in_closed_elsewhere() {
    let fixture = Fixture::new(Disk::Server, Landing::Home);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    let before = navigation.state().current();
    navigation.sign_in_closed();
    assert_eq!(navigation.state().current(), before);
}

#[test]
fn sign_in_closed_while_the_value_is_not_sign_in_above_home_changes_nothing() {
    inside(sign_in_closed_elsewhere);
}

fn landing_cleared_in_the_file() {
    let fixture = Fixture::new(Disk::Server, Landing::SignIn);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    // What the acknowledge of the shell does (#573).
    let file = BootstrapFile::new(&fixture.config);
    file.update(|state| {
        state.landing = Landing::None;
        Keep::Changed(())
    })
    .expect("cleared");
    assert_eq!(
        entry(&fixture.config).expect("entry").landing,
        Landing::None
    );
    assert_eq!(
        navigation.state().current().start,
        StartDestination::HomeWithSignIn
    );
}

#[test]
fn clearing_the_landing_field_in_the_file_does_not_change_the_start() {
    inside(landing_cleared_in_the_file);
}

async fn signed_out_three_ways() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let none = session(Who::Guest);
    let at_start = fixture.navigation(&none).state().current();
    let logout = session(Who::User);
    let navigation = fixture.navigation(&logout);
    assert_eq!(navigation.state().current().standing, Standing::SignedIn);
    logout.detach();
    let ended = session(Who::User);
    let ended_navigation = fixture.navigation(&ended);
    // The server refused the refresh; the sign-out of the app tier follows (#555).
    assert!(ended.refresh().await.is_err());
    ended.detach();
    assert_eq!(navigation.state().current(), at_start);
    assert_eq!(ended_navigation.state().current(), at_start);
    assert_eq!(at_start.standing, expected_standing(Who::Guest));
    let settings = navigation.open(&Destination::SettingsHub);
    assert_eq!(settings, Destination::SettingsHub);
}

#[test]
fn every_way_to_be_signed_out_reports_the_same_value_and_none_answers_sign_in() {
    run(signed_out_three_ways());
}

fn changing_server_input() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    assert_eq!(
        navigation.state().current().server_change,
        ServerChange::Idle
    );
    navigation.set_server_change(ServerChange::Changing);
    assert_eq!(
        navigation.state().current().server_change,
        ServerChange::Changing
    );
    navigation.set_server_change(ServerChange::Idle);
    assert_eq!(
        navigation.state().current().server_change,
        ServerChange::Idle
    );
}

#[test]
fn the_changing_server_redirect_is_reported_while_its_input_is_set() {
    inside(changing_server_input);
}

fn late_subscriber() {
    let fixture = Fixture::new(Disk::Server, Landing::None);
    let held = session(Who::User);
    let navigation = fixture.navigation(&held);
    held.detach();
    navigation.set_server_change(ServerChange::Changing);
    let late = navigation.state().current();
    assert_eq!(late.server_change, ServerChange::Changing);
    assert_eq!(late.standing, expected_standing(Who::Guest));
}

#[test]
fn a_late_subscriber_sees_the_current_value() {
    inside(late_subscriber);
}

fn signed_in_command_latches_between_updates() {
    let fixture = Fixture::new(Disk::Server, Landing::SignIn);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    store_token(&held);
    let _ = navigation.signed_in(None);
    held.detach();
    assert_eq!(navigation.state().current().start, StartDestination::Home);
}

#[test]
fn the_signed_in_command_latches_even_when_the_auth_changes_coalesce() {
    inside(signed_in_command_latches_between_updates);
}

fn flip(held: &Session) {
    for _ in 0..20 {
        store_token(held);
        held.detach();
    }
}

fn stress_once() {
    let fixture = Fixture::new(Disk::Server, Landing::SignIn);
    let held = session(Who::Guest);
    let navigation = fixture.navigation(&held);
    let published = navigation.state();
    let flipper = std::thread::spawn({
        let held = Arc::clone(&held);
        move || flip(&held)
    });
    for _ in 0..50 {
        let _ = navigation.state();
        navigation.server_saved();
        navigation.sign_in_closed();
    }
    flipper.join().expect("flipper");
    // Let the follower task publish what it saw last, then read the published value before any
    // command recomputes it.
    std::thread::sleep(Duration::from_millis(10));
    let before = published.current();
    assert_eq!(before.standing, expected_standing(Who::Guest));
    assert_eq!(before, navigation.state().current());
}

#[test]
fn the_published_state_equals_the_one_computed_from_the_final_auth_after_a_race() {
    for _ in 0..300 {
        inside(stress_once);
    }
}
