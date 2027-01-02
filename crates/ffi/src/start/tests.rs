use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_app::bootstrap::{Bootstrap, Landing};
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::recovery::RecoveryError;
use gatuno_app::sign_out::ClearSessionPending;
use gatuno_core::{DeviceId, ErrorCode, ServerAddress, ServerOrigin};
use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, CredentialFallback, ElapsedRealtime, Lifecycle,
    NetworkKind, PromptOutcome, StartValues,
};
use gatuno_session::{Credentials, Owner, Secret, SecretId, SecretStore, SecretStoreError, Token};
use gatuno_store::{DATABASE_FILE, Migration, MigrationSet, Tier};
use tempfile::TempDir;

use super::{Started, Steps, start};
use crate::app_lock::AppLockChangeError;
use crate::init_error::InitError;
use crate::settings::SettingsWriteError;

/// A closed port of this machine: the probe `http` starts for a saved server stays local, and
/// no test waits for its answer.
const SERVER: &str = "https://127.0.0.1:9/api";

const CANDIDATE: &str = "123e4567-e89b-12d3-a456-426614174000";

const TIER_ORDER: [&str; 25] = [
    "core_info",
    "logging",
    "store",
    "session",
    "http",
    "realtime",
    "images",
    "device",
    "preferences",
    "account",
    "content",
    "progress",
    "downloads",
    "authentication",
    "profile",
    "settings",
    "app_lock",
    "home",
    "library",
    "browse",
    "book_details",
    "reader",
    "book_requests",
    "certificates",
    "app",
];

const SETS: [&str; 7] = [
    "gatuno-account",
    "gatuno-book-requests",
    "gatuno-browse",
    "gatuno-content",
    "gatuno-downloads",
    "gatuno-images",
    "gatuno-progress",
];

type Journal = Arc<Mutex<Vec<String>>>;

fn note(journal: &Journal, entry: impl Into<String>) {
    journal
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(entry.into());
}

fn entries(journal: &Journal) -> Vec<String> {
    journal
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// An empty secret store that notes each read, or fails each one.
#[derive(Debug)]
enum Store {
    Empty,
    Failing,
}

impl SecretStore for Store {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        match self {
            Self::Empty => Ok(None),
            Self::Failing => Err(SecretStoreError::Transient),
        }
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

#[derive(Debug)]
struct NoPrompt;

#[async_trait::async_trait]
impl BiometricPrompt for NoPrompt {
    async fn prompt(&self, _: CredentialFallback) -> PromptOutcome {
        PromptOutcome::NoUi
    }
}

fn config_under(directory: &TempDir) -> Config {
    let root = directory.path();
    Config {
        bootstrap_dir: BootstrapDir::new(root.join("boot")),
        settings_file: SettingsFile::new(root.join("settings.json")),
        store_dir: StoreDir::new(root.join("store")),
        cover_dir: CoverDir::new(root.join("covers")),
        page_cache_dir: PageCacheDir::new(root.join("pages")),
        download_dir: DownloadDir::new(root.join("downloads")),
        log_dir: LogDir::new(root.join("logs")),
        store_trash: TrashDir::new(root.join("store.trash")),
        cover_trash: TrashDir::new(root.join("covers.trash")),
        page_cache_trash: TrashDir::new(root.join("pages.trash")),
        download_trash: TrashDir::new(root.join("downloads.trash")),
        log_trash: TrashDir::new(root.join("logs.trash")),
        device_id_candidate: DeviceId::new(CANDIDATE).unwrap(),
        secret_store: Arc::new(Store::Empty),
        biometric_prompt: Arc::new(NoPrompt),
        device_start: background(),
    }
}

fn background() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Background,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

/// The real steps, with each crate build noted in `journal`.
fn noting(journal: &Journal) -> Steps {
    let seen = Arc::clone(journal);
    Steps {
        building: Box::new(move |name| note(&seen, name)),
        ..Steps::real()
    }
}

fn failure(config: Config, steps: &Steps) -> InitError {
    start(config, steps).map(drop).unwrap_err()
}

#[test]
fn every_crate_is_built_once_in_tier_order() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let started: Started = start(config_under(&directory), &noting(&journal)).unwrap();
    assert_eq!(entries(&journal), TIER_ORDER);
    assert_eq!(started.crates.app.landing(), Landing::None);
    assert!(directory.path().join("store").join(DATABASE_FILE).is_file());
}

#[test]
fn the_migration_sets_are_those_of_the_crates_that_own_tables() {
    let sets = (Steps::real().migrations)();
    let mut names: Vec<_> = sets.iter().map(MigrationSet::name).collect();
    names.sort_unstable();
    assert_eq!(names, SETS);
}

#[test]
fn recovery_runs_before_any_database_or_crate() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let database = directory.path().join("store").join(DATABASE_FILE);
    let seen = Arc::clone(&journal);
    let steps = Steps {
        recovery: Box::new(move |_| {
            assert!(entries(&seen).is_empty(), "a crate was built first");
            assert!(!database.exists(), "a database was opened first");
            note(&seen, "recovery");
            Ok(())
        }),
        ..noting(&journal)
    };
    start(config_under(&directory), &steps).map(drop).unwrap();
    assert_eq!(entries(&journal).first().unwrap(), "recovery");
}

#[test]
fn preferences_is_opened_over_the_settings_file_of_the_config_record() {
    let directory = TempDir::new().unwrap();
    let text = r#"{"version":1,"appearance":{"theme":"dark"},"reader":{"font_size":24}}"#;
    std::fs::write(directory.path().join("settings.json"), text).unwrap();
    let started = start(config_under(&directory), &Steps::real()).unwrap();
    let settings = started.crates.domains.preferences.settings();
    assert_eq!(settings.theme().get(), gatuno_preferences::Theme::Dark);
    assert_eq!(settings.reader().get().font_size.get(), 24);
}

/// The commands of the settings hub go through the gate, are stored in the order Kotlin called
/// them, and nothing is queued once the gate refuses.
#[test]
fn the_settings_hub_of_the_built_core_stores_through_the_gate() {
    use gatuno_preferences::Theme;
    let directory = TempDir::new().unwrap();
    let started = start(config_under(&directory), &Steps::real()).unwrap();
    let hub = started.crates.features.settings.open_hub().unwrap();
    let stored = started.runtime.block_on(async {
        tokio::join!(hub.set_theme(Theme::Dracula), hub.set_theme(Theme::Slate))
    });
    assert_eq!(stored, (Ok(()), Ok(())));
    assert_eq!(hub.state().unwrap().theme, Theme::Slate);
    started.gate.refuse(ErrorCode::ChangingServer);
    let refused = started.runtime.block_on(hub.set_theme(Theme::Light));
    let code = ErrorCode::ChangingServer;
    assert_eq!(refused, Err(SettingsWriteError::Shared { code }));
    let settings = started.crates.domains.preferences.settings();
    assert_eq!(settings.theme().get(), Theme::Slate);
}

/// The page of the built core follows its device: the test starts in the background, where every
/// change is ignored. A change asked for once the gate refuses is not made.
#[test]
fn the_app_lock_page_of_the_built_core_goes_through_the_gate() {
    use gatuno_device::{AppState, ElapsedRealtime};
    use gatuno_preferences::DeviceCredential;
    let directory = TempDir::new().unwrap();
    let started = start(config_under(&directory), &Steps::real()).unwrap();
    let page = started.crates.features.app_lock.open_page().unwrap();
    let allow = || page.set_device_credential(DeviceCredential::Allowed);
    let away = started.runtime.block_on(allow());
    assert_eq!(away, Err(AppLockChangeError::Ignored));
    let device = &started.crates.capabilities.device;
    device.set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(1));
    assert_eq!(started.runtime.block_on(allow()), Ok(()));
    started.gate.refuse(ErrorCode::ChangingServer);
    let code = ErrorCode::ChangingServer;
    let refused = started.runtime.block_on(allow());
    assert_eq!(refused, Err(AppLockChangeError::Shared { code }));
}

/// A bootstrap entry that answers values of its own, and a sign-out step that notes its input.
fn stand_ins(journal: &Journal, clear: Result<(), InitError>) -> Steps {
    let (at_bootstrap, at_clear) = (Arc::clone(journal), Arc::clone(journal));
    Steps {
        bootstrap: Box::new(move |config| {
            note(&at_bootstrap, "bootstrap");
            Ok(Bootstrap {
                server: Some(ServerAddress::new(SERVER).unwrap()),
                device_id: config.device_id_candidate.clone(),
                clear_session: ClearSessionPending::Pending,
                landing: Landing::SignIn,
            })
        }),
        pending_clear: Box::new(move |pending, _| {
            note(&at_clear, format!("clear {pending:?}"));
            clear
        }),
        ..noting(journal)
    }
}

#[test]
fn the_bootstrap_values_reach_the_clear_step_http_and_the_app_crate() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let started = start(config_under(&directory), &stand_ins(&journal, Ok(()))).unwrap();
    let seen = entries(&journal);
    assert_eq!(
        seen.iter().take(3).collect::<Vec<_>>(),
        ["bootstrap", "clear Pending", "core_info"]
    );
    assert_eq!(seen.len(), TIER_ORDER.len().saturating_add(2));
    assert_eq!(
        started.crates.capabilities.http.inner().base_url(),
        Some(&ServerAddress::new(SERVER).unwrap())
    );
    assert_eq!(started.crates.app.landing(), Landing::SignIn);
}

#[test]
fn a_failed_clear_is_secret_store_unavailable_and_builds_nothing() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let steps = stand_ins(&journal, Err(InitError::SecretStoreUnavailable));
    assert_eq!(
        failure(config_under(&directory), &steps),
        InitError::SecretStoreUnavailable
    );
    assert_eq!(entries(&journal), ["bootstrap", "clear Pending"]);
}

#[test]
fn a_failed_recovery_and_an_unreadable_bootstrap_file_stop_the_start() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let recovery = Steps {
        recovery: Box::new(|_| {
            Err(InitError::RecoveryFailed {
                reason: RecoveryError::StorageFull,
            })
        }),
        ..noting(&journal)
    };
    assert_eq!(
        failure(config_under(&directory), &recovery),
        InitError::RecoveryFailed {
            reason: RecoveryError::StorageFull
        }
    );
    let bootstrap = Steps {
        bootstrap: Box::new(|_| Err(InitError::BootstrapUnreadable)),
        ..noting(&journal)
    };
    assert_eq!(
        failure(config_under(&directory), &bootstrap),
        InitError::BootstrapUnreadable
    );
    assert!(entries(&journal).is_empty());
}

#[test]
fn a_store_directory_that_is_a_file_is_storage_unavailable() {
    let directory = TempDir::new().unwrap();
    std::fs::write(directory.path().join("store"), b"").unwrap();
    let journal = Journal::default();
    assert_eq!(
        failure(config_under(&directory), &noting(&journal)),
        InitError::StorageUnavailable
    );
    assert_eq!(entries(&journal), ["core_info", "logging", "store"]);
}

#[test]
fn a_bad_migration_is_migration_failed() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let steps = Steps {
        migrations: Box::new(|| {
            vec![MigrationSet::new(
                "broken",
                Tier::Domain,
                &[Migration {
                    version: 1,
                    sql: "NOT SQL",
                }],
            )]
        }),
        ..noting(&journal)
    };
    assert_eq!(
        failure(config_under(&directory), &steps),
        InitError::MigrationFailed
    );
    assert_eq!(entries(&journal), ["core_info", "logging", "store"]);
}

#[test]
fn a_secret_store_that_cannot_answer_stops_before_http() {
    let directory = TempDir::new().unwrap();
    let journal = Journal::default();
    let config = Config {
        secret_store: Arc::new(Store::Failing),
        ..config_under(&directory)
    };
    assert_eq!(
        failure(config, &noting(&journal)),
        InitError::SecretStoreUnavailable
    );
    assert_eq!(
        entries(&journal),
        ["core_info", "logging", "store", "session"]
    );
}

/// A request is complete at the end of its headers, or of the refresh call's `{}` body.
fn is_complete(request: &[u8]) -> bool {
    request.ends_with(b"\r\n\r\n{}")
        || (request.starts_with(b"GET") && request.ends_with(b"\r\n\r\n"))
}

fn read_request(stream: &mut TcpStream) -> String {
    let (mut request, mut chunk) = (Vec::new(), [0; 1024]);
    let mut count = 1;
    while count > 0 && !is_complete(&request) {
        count = stream.read(&mut chunk).unwrap_or(0);
        request.extend(chunk.iter().take(count));
    }
    String::from_utf8_lossy(&request).to_lowercase()
}

/// Answers with new tokens and hands the request to the test.
fn answer(mut stream: TcpStream, seen: &Sender<String>) {
    let request = read_request(&mut stream);
    let body = r#"{"accessToken":"new-access","refreshToken":"rotated"}"#;
    let length = body.len();
    let reply = format!(
        "HTTP/1.1 201 Created\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
    );
    stream.write_all(reply.as_bytes()).ok();
    seen.send(request).ok();
}

fn serve(listener: &TcpListener, seen: &Sender<String>) {
    for stream in listener.incoming().flatten() {
        answer(stream, seen);
    }
}

/// A server on this machine, and the requests it gets.
fn local_server() -> (ServerOrigin, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = channel();
    std::thread::spawn(move || serve(&listener, &sender));
    let origin = ServerOrigin::new(&format!("http://{address}")).unwrap();
    (origin, receiver)
}

/// The real steps, with `origin` as the saved server.
fn on_server(origin: ServerOrigin) -> Steps {
    Steps {
        bootstrap: Box::new(move |config| {
            Ok(Bootstrap {
                server: Some(origin.clone().into()),
                device_id: config.device_id_candidate.clone(),
                clear_session: ClearSessionPending::None,
                landing: Landing::None,
            })
        }),
        ..Steps::real()
    }
}

#[test]
fn a_refresh_of_the_built_core_reaches_the_refresh_endpoint() {
    let directory = TempDir::new().unwrap();
    let (origin, requests) = local_server();
    let steps = on_server(origin.clone());
    let started = start(config_under(&directory), &steps).unwrap();
    let session = started.crates.capabilities.session.inner();
    let held = Credentials::new(origin.clone(), Token::new("access"), Token::new("held"));
    session.store_sign_in(held).unwrap();
    started.runtime.block_on(session.refresh()).unwrap();
    assert_eq!(
        session.refresh_token_for(&origin),
        Some(Token::new("rotated"))
    );
    // The reachability probe of `http` reaches the server too.
    let refresh = requests
        .iter()
        .find(|request| request.starts_with("post /auth/refresh "))
        .unwrap();
    assert!(refresh.contains("cookie: refreshtoken=held"));
}

#[test]
fn a_lifecycle_change_of_the_built_core_reaches_the_wiring() {
    // #588: the start holds the wiring, so a foreground makes the client probe the server.
    let directory = TempDir::new().unwrap();
    let (origin, requests) = local_server();
    let started = start(config_under(&directory), &on_server(origin)).unwrap();
    while requests.recv_timeout(Duration::from_millis(500)).is_ok() {}
    let device = started.crates.capabilities.device.inner();
    device.set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(1));
    let probe = requests.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(probe.starts_with("get /health/liveness"), "{probe}");
}

/// Sets its flag when dropped, so a test sees a task was torn down.
struct SetOnDrop(Arc<AtomicBool>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

async fn hold(_guard: SetOnDrop) {
    std::future::pending::<()>().await;
}

#[test]
fn nothing_keeps_running_after_a_failed_start() {
    let directory = TempDir::new().unwrap();
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stopped);
    let steps = Steps {
        pending_clear: Box::new(move |_, _| {
            let guard = SetOnDrop(Arc::clone(&flag));
            tokio::spawn(hold(guard));
            Err(InitError::SecretStoreUnavailable)
        }),
        ..Steps::real()
    };
    assert_eq!(
        failure(config_under(&directory), &steps),
        InitError::SecretStoreUnavailable
    );
    assert!(stopped.load(Ordering::SeqCst));
}

/// The store of `directory`, opened with the sets of the real start.
fn open_store(directory: &TempDir) -> gatuno_store::Database {
    let sets = (Steps::real().migrations)();
    gatuno_store::Database::open(&directory.path().join("store"), &sets).unwrap()
}

/// Whether the store of `directory` holds a cached book of the id.
fn holds_book(directory: &TempDir, book: &str) -> bool {
    let database = open_store(directory);
    let connection = database.connection();
    let sql = "SELECT COUNT(*) FROM content_books WHERE id = ?1";
    let count = connection.query_row(sql, [book], |row| row.get::<_, i64>(0));
    let held = count.unwrap() == 1;
    drop(connection);
    held
}

/// Caches a book last read `days` days ago.
fn cache_book(directory: &TempDir, book: &str, days: u32) {
    let database = open_store(directory);
    let connection = database.connection();
    let sql = "INSERT INTO content_books \
               (owner, id, title, title_folded, cached_at, last_accessed_at) \
               VALUES ('guest', ?1, 'T', 't', 0, unixepoch('now', ?2))";
    let inserted = connection.execute(sql, (book, format!("-{days} days")));
    drop(connection);
    inserted.unwrap();
}

#[test]
fn the_start_evicts_books_not_read_for_90_days_and_keeps_the_others() {
    let directory = TempDir::new().unwrap();
    drop(start(config_under(&directory), &Steps::real()).unwrap());
    let (old, fresh) = (CANDIDATE, "123e4567-e89b-12d3-a456-426614174001");
    cache_book(&directory, old, 100);
    cache_book(&directory, fresh, 1);
    drop(start(config_under(&directory), &Steps::real()).unwrap());
    assert!(!holds_book(&directory, old));
    assert!(holds_book(&directory, fresh));
}

#[path = "lock_tests.rs"]
mod lock_tests;
