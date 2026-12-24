//! Startup recovery and the whole-directory wipe (#552): temporary directories, the fake secret
//! store of the testkit, injected failures and an injected stop after every step.

#![cfg(test)]

use std::collections::BTreeSet;
use std::error::Error;
use std::io::{Error as IoError, ErrorKind, Result as IoResult};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;

use gatuno_app::bootstrap::{
    BootstrapFile, Keep, Landing, MarkerLanding, ShellCleanup, State, entry,
};
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::recovery::engine::{Flow, Operations, Outcome, Real, Root, Step, run_with};
use gatuno_app::recovery::{Cleanup, RecoveryError, run};
use gatuno_app::sign_out::ClearSessionPending;
use gatuno_core::{DeviceId, ServerAddress};
use gatuno_device::{
    AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_session::{Owner, Secret, SecretId, SecretName, SecretStore};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

const CANDIDATE: &str = "123e4567-e89b-12d3-a456-426614174000";
const OLD: &str = "https://old.example/api";
const NEW: &str = "https://new.example/api";
/// Every step a run can stop after, in order.
const STEPS: [Step; 12] = [
    Step::Renamed(Root::Store),
    Step::Moved(Root::Store),
    Step::Renamed(Root::Covers),
    Step::Moved(Root::Covers),
    Step::Renamed(Root::PageCache),
    Step::Moved(Root::PageCache),
    Step::Renamed(Root::Downloads),
    Step::Moved(Root::Downloads),
    Step::Renamed(Root::Logs),
    Step::Moved(Root::Logs),
    Step::SecretsCleared,
    Step::FileWritten,
];
const ROOTS: [&str; 5] = ["store", "covers", "pages", "downloads", "logs"];

type Outcomes = Result<(), Box<dyn Error>>;

/// A home with a bootstrap file that holds a marker, data in every root and secrets of both
/// owners.
struct Home {
    dir: TempDir,
    config: Config,
    secrets: Arc<FakeSecretStore>,
}

impl Home {
    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn file(&self) -> BootstrapFile {
        BootstrapFile::new(&self.config)
    }

    fn json(&self) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_slice(&std::fs::read(
            self.root().join("boot/bootstrap.json"),
        )?)?)
    }
}

fn start_values() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Background,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

fn config_in(root: &Path, secrets: &Arc<FakeSecretStore>) -> Result<Config, Box<dyn Error>> {
    let under = |name: &str| root.join(name);
    let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(secrets);
    Ok(Config {
        bootstrap_dir: BootstrapDir::new(under("boot")),
        settings_file: SettingsFile::new(under("settings/settings.json")),
        store_dir: StoreDir::new(under("store")),
        cover_dir: CoverDir::new(under("covers")),
        page_cache_dir: PageCacheDir::new(under("pages")),
        download_dir: DownloadDir::new(under("downloads")),
        log_dir: LogDir::new(under("logs")),
        store_trash: TrashDir::new(under("store.trash")),
        cover_trash: TrashDir::new(under("covers.trash")),
        page_cache_trash: TrashDir::new(under("pages.trash")),
        download_trash: TrashDir::new(under("downloads.trash")),
        log_trash: TrashDir::new(under("logs.trash")),
        device_id_candidate: DeviceId::new(CANDIDATE)?,
        secret_store: store,
        biometric_prompt: Arc::new(FakeBiometricPrompt::new()),
        device_start: start_values(),
    })
}

fn secret(owner: Owner, name: &str) -> Result<(SecretId, Secret), Box<dyn Error>> {
    Ok((
        SecretId::new(owner, SecretName::new(name)?),
        Secret::new(b"value".to_vec()),
    ))
}

/// The document of a start with a pending change to [`NEW`], a pending sign-out clear, and a
/// field of a later version.
fn marker_document() -> Value {
    json!({
        "version": 1,
        "server": OLD,
        "device_id": CANDIDATE,
        "marker": { "server": NEW, "landing": "sign_in" },
        "clear_session": "pending",
        "later_field": { "kept": 7 },
    })
}

fn home() -> Result<Home, Box<dyn Error>> {
    let dir = tempdir()?;
    let secrets = Arc::new(FakeSecretStore::new());
    let config = config_in(dir.path(), &secrets)?;
    std::fs::create_dir_all(dir.path().join("boot"))?;
    std::fs::write(
        dir.path().join("boot/bootstrap.json"),
        serde_json::to_vec(&marker_document())?,
    )?;
    for name in ROOTS {
        let nested = dir.path().join(name).join("deep/er");
        std::fs::create_dir_all(&nested)?;
        std::fs::write(nested.join("file.bin"), b"data")?;
        std::fs::write(dir.path().join(name).join("top.bin"), b"data")?;
    }
    std::fs::create_dir_all(dir.path().join("settings"))?;
    std::fs::write(dir.path().join("settings/settings.json"), b"{\"keep\":1}")?;
    let (address, value) = secret(Owner::Session, "tokens")?;
    secrets.write(&address, &value)?;
    let (address, value) = secret(Owner::Preferences, "app_lock")?;
    secrets.write(&address, &value)?;
    Ok(Home {
        dir,
        config,
        secrets,
    })
}

/// Every path under `dir`, relative, a symlink counted as itself.
fn listing(dir: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut found = BTreeSet::new();
    collect(dir, dir, &mut found)?;
    Ok(found)
}

fn collect(top: &Path, dir: &Path, found: &mut BTreeSet<String>) -> Outcomes {
    for path in children_of(dir)? {
        found.insert(path.strip_prefix(top)?.display().to_string());
    }
    for sub in children_of(dir)?
        .into_iter()
        .filter(|path| is_directory(path))
    {
        collect(top, &sub, found)?;
    }
    Ok(())
}

fn children_of(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        paths.push(entry?.path());
    }
    Ok(paths)
}

/// Whether `path` is a directory itself, not a link to one.
fn is_directory(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_dir())
}

/// How a test scripts the operations: everything real unless a field says otherwise.
#[derive(Debug, Default)]
struct Script {
    halt_after: Option<Step>,
    fail_rename: Option<ErrorKind>,
    fail_remove_of: Option<PathBuf>,
    fail_switch: Option<ErrorKind>,
    /// How many syncs fail before they work.
    fail_syncs: AtomicUsize,
    /// How many syncs were asked for.
    syncs: AtomicUsize,
    /// A delete of this path removes one entry and then dies, as a killed process would.
    die_inside: Option<PathBuf>,
}

impl Operations for Script {
    fn rename(&self, source: &Path, target: &Path) -> IoResult<()> {
        self.fail_rename
            .map_or_else(|| Real.rename(source, target), |kind| Err(kind.into()))
    }

    fn remove_tree(&self, path: &Path) -> IoResult<()> {
        self.die_inside
            .as_deref()
            .filter(|dying| *dying == path)
            .map(half_delete)
            .or_else(|| blocked(self.fail_remove_of.as_deref(), path).map(Err))
            .unwrap_or_else(|| Real.remove_tree(path))
    }

    fn sync_directory(&self, path: &Path) -> IoResult<()> {
        self.syncs.fetch_add(1, Ordering::SeqCst);
        let failing = self
            .fail_syncs
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, take_one);
        failing.map_or_else(
            |_| Real.sync_directory(path),
            |_| Err(ErrorKind::Other.into()),
        )
    }

    fn before_switch(&self) -> IoResult<()> {
        self.fail_switch.map_or(Ok(()), |kind| Err(kind.into()))
    }

    fn after(&self, step: Step) -> Flow {
        self.halt_after
            .filter(|halt| *halt == step)
            .map_or(Flow::Continue, |_| Flow::Halt)
    }
}

fn take_one(left: usize) -> Option<usize> {
    left.checked_sub(1)
}

/// Removes the first entry under `path` and stops there, with an error.
fn half_delete(path: &Path) -> IoResult<()> {
    let first = std::fs::read_dir(path)?.next().transpose()?;
    first.map_or(Ok(()), |entry| Real.remove_tree(&entry.path()))?;
    Err(ErrorKind::Interrupted.into())
}

/// A full disk for the one path the script names.
fn blocked(target: Option<&Path>, path: &Path) -> Option<IoError> {
    (target == Some(path)).then(|| ErrorKind::StorageFull.into())
}

/// Waits for the background sweep.
fn wait(sweep: Option<JoinHandle<()>>) {
    if let Some(handle) = sweep {
        drop(handle.join());
    }
}

fn run_script(home: &Home, script: Script) -> Result<Outcome, RecoveryError> {
    let operations: Arc<dyn Operations> = Arc::new(script);
    run_with(&home.config, &operations)
}

/// Runs to the end and waits for the sweep.
fn finish(home: &Home, script: Script) -> Outcomes {
    match run_script(home, script)? {
        Outcome::Finished(sweep) => {
            wait(sweep);
            Ok(())
        }
        Outcome::Halted(step) => Err(format!("halted at {step:?}").into()),
    }
}

fn server_of(home: &Home) -> Result<Option<ServerAddress>, Box<dyn Error>> {
    Ok(home.file().read()?.server)
}

fn marker_of(home: &Home) -> Result<bool, Box<dyn Error>> {
    Ok(home.file().read()?.marker.is_some())
}

/// What is left of the old world: data in a root or in a trash, or the session secrets.
fn old_data_left(home: &Home) -> bool {
    let in_roots = ROOTS.iter().any(|name| home.root().join(name).exists());
    in_roots || home.secrets.entry_count(Owner::Session) > 0
}

#[test]
fn recovery_runs_with_nothing_else_constructed() {
    let home = home().expect("ok");
    run(&home.config).expect("ok");
    // The sweep runs in the background; this test only needs the call to return and succeed.
    assert!(!marker_of(&home).expect("ok"));
}

#[test]
fn with_no_marker_only_the_trash_is_swept() {
    let home = home().expect("ok");
    let mut document = marker_document();
    document["marker"] = Value::Null;
    std::fs::write(
        home.root().join("boot/bootstrap.json"),
        serde_json::to_vec(&document).expect("ok"),
    )
    .expect("ok");
    std::fs::create_dir_all(home.root().join("store.trash/old")).expect("ok");
    std::fs::write(home.root().join("store.trash/old/leftover"), b"x").expect("ok");
    let before = std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok");
    let kept = listing(&home.root().join("store")).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert!(!home.root().join("store.trash").exists());
    assert_eq!(listing(&home.root().join("store")).expect("ok"), kept);
    assert_eq!(
        std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok"),
        before
    );
    assert_eq!(home.secrets.entry_count(Owner::Session), 1);
}

fn assert_wiped(home: &Home) {
    let left: Vec<&str> = ROOTS
        .iter()
        .copied()
        .filter(|name| home.root().join(name).exists())
        .collect();
    assert_eq!(left, Vec::<&str>::new());
    let trash_left = ROOTS
        .iter()
        .any(|name| home.root().join(format!("{name}.trash")).exists());
    assert!(!trash_left, "the sweep removes the trash");
    assert_eq!(home.secrets.entry_count(Owner::Session), 0);
    assert_eq!(home.secrets.entry_count(Owner::Preferences), 1);
}

#[test]
fn with_a_marker_every_root_and_the_session_secrets_go_and_the_file_switches() {
    let home = home().expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_wiped(&home);
    let state = home.file().read().expect("ok");
    assert_eq!(state.server, Some(ServerAddress::new(NEW).expect("ok")));
    assert_eq!(state.marker, None);
    assert_eq!(state.landing, Landing::SignIn);
    assert_eq!(state.shell_cleanup, ShellCleanup::Pending);
    assert_eq!(state.clear_session, ClearSessionPending::Pending);
    assert_eq!(state.device_id().as_str(), CANDIDATE);
    assert_eq!(
        home.json().expect("ok")["later_field"],
        json!({ "kept": 7 })
    );
}

#[test]
fn the_settings_file_the_protected_settings_and_the_device_id_are_untouched() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("ok");
    assert_eq!(
        std::fs::read(home.root().join("settings/settings.json")).expect("ok"),
        b"{\"keep\":1}"
    );
    assert_eq!(home.secrets.entry_count(Owner::Preferences), 1);
    assert_eq!(
        home.file().read().expect("ok").device_id().as_str(),
        CANDIDATE
    );
}

fn land_home(state: &mut State) -> Keep<()> {
    if let Some(marker) = state.marker.as_mut() {
        marker.landing = MarkerLanding::Home;
    }
    Keep::Changed(())
}

#[test]
fn a_home_lands_on_home_when_the_marker_says_so() {
    let home = home().expect("ok");
    home.file().update(land_home).expect("ok");
    finish(&home, Script::default()).expect("ok");
    assert_eq!(home.file().read().expect("ok").landing, Landing::Home);
}

#[test]
fn a_missing_source_counts_as_done() {
    let home = home().expect("ok");
    for name in ["covers", "downloads"] {
        std::fs::remove_dir_all(home.root().join(name)).expect("ok");
    }
    finish(&home, Script::default()).expect("ok");
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn running_again_after_it_finished_changes_nothing() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("ok");
    let file = std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok");
    let tree = listing(home.root()).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok"),
        file
    );
    assert_eq!(listing(home.root()).expect("ok"), tree);
}

/// The new URL is never active while old data or old secrets remain.
fn assert_state_after(home: &Home, step: Step) {
    let url = server_of(home).expect("server");
    let switched = url == Some(ServerAddress::new(NEW).expect("new"));
    assert_eq!(switched, step == Step::FileWritten, "{step:?}");
    assert_eq!(marker_of(home).expect("marker"), !switched, "{step:?}");
    assert!(!(switched && old_data_left(home)), "{step:?}");
}

/// Stops a fresh home after `step`, checks it, runs again and returns the end state.
fn stopped_then_finished(step: Step) -> (Value, BTreeSet<String>) {
    let home = home().expect("ok");
    let script = Script {
        halt_after: Some(step),
        ..Script::default()
    };
    let halted = run_script(&home, script).expect("ok");
    assert!(matches!(halted, Outcome::Halted(stopped) if stopped == step));
    assert_state_after(&home, step);
    finish(&home, Script::default()).expect("ok");
    assert_wiped(&home);
    (home.json().expect("ok"), listing(home.root()).expect("ok"))
}

#[test]
fn a_stop_after_every_step_is_finished_by_the_next_run_and_ends_in_the_same_state() {
    let reference = home().expect("ok");
    finish(&reference, Script::default()).expect("ok");
    let expected = (
        reference.json().expect("ok"),
        listing(reference.root()).expect("ok"),
    );

    for step in STEPS {
        assert_eq!(stopped_then_finished(step), expected, "{step:?}");
    }
}

#[test]
fn a_stale_trash_left_by_an_interrupted_wipe_is_replaced() {
    // A trash already exists when the root moves again.
    let home = home().expect("ok");
    std::fs::create_dir_all(home.root().join("store.trash/stale")).expect("ok");
    std::fs::write(home.root().join("store.trash/stale/file"), b"x").expect("ok");
    finish(&home, Script::default()).expect("ok");
    assert!(!home.root().join("store.trash").exists());
    assert!(!home.root().join("store").exists());
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn a_symlink_in_the_tree_is_unlinked_and_its_target_survives() {
    let home = home().expect("ok");
    let outside = tempdir().expect("ok");
    std::fs::write(outside.path().join("precious"), b"keep").expect("ok");
    std::os::unix::fs::symlink(outside.path(), home.root().join("downloads/link")).expect("ok");
    std::os::unix::fs::symlink(
        outside.path().join("precious"),
        home.root().join("logs/file-link"),
    )
    .expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(outside.path().join("precious")).expect("ok"),
        b"keep"
    );
    assert!(!home.root().join("downloads").exists());
}

#[test]
fn a_root_that_is_a_symlink_is_unlinked_and_its_target_survives() {
    let home = home().expect("ok");
    let outside = tempdir().expect("ok");
    std::fs::write(outside.path().join("precious"), b"keep").expect("ok");
    std::fs::remove_dir_all(home.root().join("covers")).expect("ok");
    std::os::unix::fs::symlink(outside.path(), home.root().join("covers")).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(outside.path().join("precious")).expect("ok"),
        b"keep"
    );
    assert!(std::fs::symlink_metadata(home.root().join("covers")).is_err());
}

#[test]
fn a_symlink_in_the_trash_is_never_followed_by_the_sweep() {
    let home = home().expect("ok");
    let outside = tempdir().expect("ok");
    std::fs::write(outside.path().join("precious"), b"keep").expect("ok");
    std::fs::create_dir_all(home.root().join("pages.trash")).expect("ok");
    std::os::unix::fs::symlink(outside.path(), home.root().join("pages.trash/link")).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(outside.path().join("precious")).expect("ok"),
        b"keep"
    );
    assert!(!home.root().join("pages.trash").exists());
}

#[test]
fn read_only_files_and_directories_are_removed() {
    use std::os::unix::fs::PermissionsExt;
    let home = home().expect("ok");
    let file = home.root().join("store/top.bin");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o400)).expect("ok");
    let nested = home.root().join("store/deep/er");
    std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o500)).expect("ok");
    let sealed = home.root().join("pages/deep");
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o000)).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert!(!home.root().join("store").exists());
    assert!(!home.root().join("pages").exists());
    assert!(!home.root().join("store.trash").exists());
    assert!(!home.root().join("pages.trash").exists());
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn a_rename_that_fails_deletes_in_place() {
    let home = home().expect("ok");
    finish(
        &home,
        Script {
            fail_rename: Some(ErrorKind::PermissionDenied),
            ..Script::default()
        },
    )
    .expect("ok");
    assert!(!old_data_left(&home));
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn a_full_disk_while_deleting_keeps_the_marker_and_the_old_url_and_the_next_run_finishes() {
    let home = home().expect("ok");
    let failed = run_script(
        &home,
        Script {
            fail_rename: Some(ErrorKind::StorageFull),
            fail_remove_of: Some(home.root().join("downloads")),
            ..Script::default()
        },
    );
    assert!(matches!(failed, Err(RecoveryError::StorageFull)));
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(OLD).expect("ok"))
    );
    assert!(marker_of(&home).expect("ok"));
    assert_eq!(home.secrets.entry_count(Owner::Session), 1);

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
    assert!(!old_data_left(&home));
}

#[test]
fn a_full_disk_at_the_last_write_keeps_the_marker_and_the_old_url() {
    let home = home().expect("ok");
    let failed = run_script(
        &home,
        Script {
            fail_switch: Some(ErrorKind::StorageFull),
            ..Script::default()
        },
    );
    assert!(matches!(failed, Err(RecoveryError::StorageFull)));
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(OLD).expect("ok"))
    );
    assert!(marker_of(&home).expect("ok"));

    finish(&home, Script::default()).expect("ok");
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn another_io_failure_at_the_last_write_is_an_io_error() {
    let home = home().expect("ok");
    let failed = run_script(
        &home,
        Script {
            fail_switch: Some(ErrorKind::PermissionDenied),
            ..Script::default()
        },
    );
    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
}

#[test]
fn a_secret_store_that_cannot_clear_keeps_the_old_url_and_the_marker() {
    let home = home().expect("ok");
    home.secrets.fail_next_calls_transient(Owner::Session, 1);

    let failed = run_script(&home, Script::default());

    assert!(matches!(failed, Err(RecoveryError::SecretStoreUnavailable)));
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(OLD).expect("ok"))
    );
    assert!(marker_of(&home).expect("ok"));
    assert_eq!(home.secrets.entry_count(Owner::Session), 1);

    finish(&home, Script::default()).expect("ok");
    assert_eq!(home.secrets.entry_count(Owner::Session), 0);
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(NEW).expect("ok"))
    );
}

#[test]
fn an_unreadable_file_is_never_rewritten_and_nothing_is_wiped() {
    let home = home().expect("ok");
    std::fs::write(home.root().join("boot/bootstrap.json"), b"{ not json").expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok"),
        b"{ not json"
    );
    assert!(home.root().join("store/top.bin").exists());
    assert_eq!(home.secrets.entry_count(Owner::Session), 1);
}

#[test]
fn a_newer_file_is_never_rewritten_and_nothing_is_wiped() {
    let home = home().expect("ok");
    let mut document = marker_document();
    document["version"] = json!(99);
    let bytes = serde_json::to_vec(&document).expect("ok");
    std::fs::write(home.root().join("boot/bootstrap.json"), &bytes).expect("ok");

    finish(&home, Script::default()).expect("ok");

    assert_eq!(
        std::fs::read(home.root().join("boot/bootstrap.json")).expect("ok"),
        bytes
    );
    assert!(home.root().join("downloads/top.bin").exists());
}

#[test]
fn a_missing_file_is_a_first_start_and_changes_nothing() {
    let home = home().expect("ok");
    std::fs::remove_file(home.root().join("boot/bootstrap.json")).expect("ok");
    finish(&home, Script::default()).expect("ok");
    assert!(!home.root().join("boot/bootstrap.json").exists());
    assert!(home.root().join("store/top.bin").exists());
}

#[test]
fn a_record_that_would_wipe_a_kept_location_is_refused_before_any_change() {
    let mut home = home().expect("ok");
    // The download directory is the parent of the bootstrap directory.
    home.config.download_dir = DownloadDir::new(home.root());
    home.config.download_trash = TrashDir::new(
        home.root()
            .parent()
            .ok_or("no parent")
            .expect("ok")
            .join("trash-of-home"),
    );
    let failed = run_script(&home, Script::default());
    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    assert!(home.root().join("boot/bootstrap.json").exists());
    assert!(home.root().join("store/top.bin").exists());
}

#[test]
fn a_trash_that_is_not_a_sibling_is_refused() {
    let mut home = home().expect("ok");
    home.config.store_trash = TrashDir::new(home.root().join("elsewhere/store.trash"));
    let failed = run_script(&home, Script::default());
    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    assert!(home.root().join("store/top.bin").exists());
}

#[test]
fn a_relative_or_repeated_path_is_refused() {
    let mut home = home().expect("ok");
    home.config.log_dir = LogDir::new(home.root().join("covers"));
    home.config.log_trash = TrashDir::new(home.root().join("covers.trash"));
    assert!(matches!(
        run_script(&home, Script::default()),
        Err(RecoveryError::InputOutput)
    ));
    home.config.log_dir = LogDir::new("relative/logs");
    home.config.log_trash = TrashDir::new("relative/logs.trash");
    assert!(matches!(
        run_script(&home, Script::default()),
        Err(RecoveryError::InputOutput)
    ));
    assert!(home.root().join("covers/top.bin").exists());
}

#[test]
fn the_acknowledge_clears_the_two_fields_and_no_other() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("ok");
    let before = home.json().expect("ok");
    assert_eq!(before["shell_cleanup"], json!("pending"));
    assert_eq!(before["landing"], json!("sign_in"));

    let cleanup = Cleanup::read(home.file());
    assert_eq!(cleanup.pending(), ShellCleanup::Pending);
    cleanup.acknowledge().expect("ok");

    let mut expected = before;
    if let Some(object) = expected.as_object_mut() {
        object.insert("shell_cleanup".to_owned(), Value::Null);
        object.insert("landing".to_owned(), Value::Null);
    }
    assert_eq!(home.json().expect("ok"), expected);
    // Nothing held in memory changed.
    assert_eq!(cleanup.pending(), ShellCleanup::Pending);
}

#[test]
fn a_start_before_the_acknowledge_still_reads_the_landing() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("ok");

    // Two more starts end before any acknowledge.
    for _ in 0..2 {
        finish(&home, Script::default()).expect("ok");
        let found = entry(&home.config).expect("ok");
        assert_eq!(found.landing, Landing::SignIn);
        assert_eq!(Cleanup::read(home.file()).pending(), ShellCleanup::Pending);
    }

    Cleanup::read(home.file()).acknowledge().expect("ok");

    assert_eq!(entry(&home.config).expect("ok").landing, Landing::None);
    assert_eq!(Cleanup::read(home.file()).pending(), ShellCleanup::None);
}

#[test]
fn an_acknowledge_that_cannot_save_leaves_both_fields_set() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("ok");
    let cleanup = Cleanup::read(home.file());
    // A directory where the temporary file goes makes the write fail before the rename.
    std::fs::create_dir(home.root().join("boot/bootstrap.json.tmp")).expect("ok");

    assert!(cleanup.acknowledge().is_err());

    let state: State = home.file().read().expect("ok");
    assert_eq!(state.landing, Landing::SignIn);
    assert_eq!(state.shell_cleanup, ShellCleanup::Pending);
}

/// Runs a failing script, then a real run, and compares the end with an undisturbed run.
fn end_of(home: &Home) -> (Value, BTreeSet<String>) {
    assert_wiped(home);
    (home.json().expect("ok"), listing(home.root()).expect("ok"))
}

fn undisturbed() -> (Value, BTreeSet<String>) {
    let reference = home().expect("ok");
    finish(&reference, Script::default()).expect("ok");
    end_of(&reference)
}

#[test]
fn a_death_in_the_middle_of_a_delete_is_finished_by_the_next_run() {
    let home = home().expect("ok");
    let failed = run_script(
        &home,
        Script {
            fail_rename: Some(ErrorKind::PermissionDenied),
            die_inside: Some(home.root().join("downloads")),
            ..Script::default()
        },
    );
    assert!(failed.is_err());
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(OLD).expect("ok"))
    );
    assert!(
        home.root().join("downloads").exists(),
        "the delete was half done"
    );

    finish(&home, Script::default()).expect("ok");

    assert_eq!(end_of(&home), undisturbed());
}

#[test]
fn a_failed_sync_after_a_rename_is_redone_when_the_root_is_already_gone() {
    let home = home().expect("ok");
    let failed = run_script(
        &home,
        Script {
            fail_syncs: AtomicUsize::new(1),
            ..Script::default()
        },
    );
    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    assert!(
        !home.root().join("store").exists(),
        "the first root was renamed"
    );

    let script = Script::default();
    let operations: Arc<dyn Operations> = Arc::new(script);
    let outcome = run_with(&home.config, &operations).expect("ok");
    let Outcome::Finished(sweep) = outcome else {
        panic!("halted");
    };
    wait(sweep);

    assert_eq!(end_of(&home), undisturbed());
}

#[test]
fn every_root_is_synced_also_when_it_is_already_gone() {
    let home = home().expect("ok");
    for name in ROOTS {
        std::fs::remove_dir_all(home.root().join(name)).expect("ok");
    }
    let script = Arc::new(Script::default());
    let operations: Arc<dyn Operations> = script.clone();
    let Outcome::Finished(sweep) = run_with(&home.config, &operations).expect("ok") else {
        panic!("halted");
    };
    wait(sweep);
    assert_eq!(script.syncs.load(Ordering::SeqCst), 5);
}

#[test]
fn the_shared_parent_is_never_changed_by_the_permission_fallback() {
    use std::os::unix::fs::PermissionsExt;
    let home = home().expect("ok");
    let parent = home.root();
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o555)).expect("ok");

    let failed = run_script(
        &home,
        Script {
            fail_rename: Some(ErrorKind::PermissionDenied),
            ..Script::default()
        },
    );

    let mode = std::fs::metadata(parent).expect("ok").permissions().mode() & 0o777;
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o755)).expect("ok");
    assert!(failed.is_err());
    assert_eq!(mode, 0o555);
}

#[test]
fn a_read_only_root_and_a_read_only_directory_inside_it_are_deleted_in_place() {
    use std::os::unix::fs::PermissionsExt;
    let home = home().expect("ok");
    let root = home.root().join("pages");
    std::fs::set_permissions(root.join("deep"), std::fs::Permissions::from_mode(0o555))
        .expect("ok");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).expect("ok");

    finish(
        &home,
        Script {
            fail_rename: Some(ErrorKind::PermissionDenied),
            ..Script::default()
        },
    )
    .expect("ok");

    assert!(!root.exists());
    assert_eq!(end_of(&home), undisturbed());
}

#[test]
fn a_tree_nested_too_deep_stops_the_delete_with_an_error() {
    let home = home().expect("ok");
    let mut deep = home.root().join("logs");
    for _ in 0..300 {
        deep.push("d");
    }
    std::fs::create_dir_all(&deep).expect("ok");

    let failed = run_script(
        &home,
        Script {
            fail_rename: Some(ErrorKind::PermissionDenied),
            ..Script::default()
        },
    );

    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    assert_eq!(
        server_of(&home).expect("ok"),
        Some(ServerAddress::new(OLD).expect("ok"))
    );
    assert!(marker_of(&home).expect("ok"));
}

/// A record that `change` edits is refused with nothing deleted.
fn assert_refused(change: impl FnOnce(&mut Home)) {
    let mut home = home().expect("ok");
    change(&mut home);
    let failed = run_script(&home, Script::default());
    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    for name in ROOTS {
        assert!(home.root().join(name).join("top.bin").exists(), "{name}");
    }
    assert!(home.root().join("boot/bootstrap.json").exists());
    assert_eq!(home.secrets.entry_count(Owner::Session), 1);
}

#[test]
fn a_path_that_climbs_out_with_a_parent_component_is_refused() {
    assert_refused(|home| {
        let root = home.root().to_path_buf();
        // `x/../boot` is the real bootstrap directory.
        home.config.log_dir = LogDir::new(root.join("x/../boot"));
        home.config.log_trash = TrashDir::new(root.join("x/../boot.trash"));
    });
}

#[test]
fn a_parent_component_in_a_trash_or_a_kept_path_is_refused() {
    assert_refused(|home| {
        let root = home.root().to_path_buf();
        home.config.cover_trash = TrashDir::new(root.join("x/../covers.trash"));
    });
    assert_refused(|home| {
        let root = home.root().to_path_buf();
        home.config.bootstrap_dir = BootstrapDir::new(root.join("x/../boot"));
    });
}

#[test]
fn a_relative_bootstrap_directory_or_settings_file_is_refused() {
    assert_refused(|home| home.config.bootstrap_dir = BootstrapDir::new("boot"));
    assert_refused(|home| {
        home.config.settings_file = SettingsFile::new("settings/settings.json");
    });
}

#[test]
fn nested_roots_are_refused() {
    assert_refused(|home| {
        let store = home.root().join("store");
        home.config.cover_dir = CoverDir::new(store.join("covers"));
        home.config.cover_trash = TrashDir::new(store.join("covers.trash"));
    });
    assert_refused(|home| {
        let store = home.root().join("store");
        home.config.cover_trash = TrashDir::new(store.join("covers.trash"));
    });
}

#[test]
fn a_root_equal_to_the_app_home_or_above_it_is_refused() {
    assert_refused(|home| {
        let parent = home.root().parent().expect("parent").to_path_buf();
        home.config.store_dir = StoreDir::new(home.root());
        home.config.store_trash = TrashDir::new(parent.join("home.trash"));
    });
    assert_refused(|home| {
        let parent = home.root().parent().expect("parent").to_path_buf();
        home.config.store_dir = StoreDir::new(&parent);
        home.config.store_trash = TrashDir::new(home.root().join("store.trash"));
    });
}

#[test]
fn a_kept_path_outside_the_app_home_is_refused() {
    assert_refused(|home| {
        let outside = tempdir().expect("ok").keep();
        home.config.settings_file = SettingsFile::new(outside.join("settings.json"));
    });
}

#[test]
fn a_symlinked_app_home_is_refused() {
    let home = home().expect("ok");
    let alias = tempdir().expect("ok");
    let link = alias.path().join("link");
    std::os::unix::fs::symlink(home.root(), &link).expect("ok");
    let config = config_in(&link, &home.secrets).expect("ok");

    let operations: Arc<dyn Operations> = Arc::new(Script::default());
    let failed = run_with(&config, &operations);

    assert!(matches!(failed, Err(RecoveryError::InputOutput)));
    assert!(home.root().join("store/top.bin").exists());
}

/// The layout of `CoreInstrumentedTest`: a brand-new root, the app home `<root>/gatuno` absent,
/// every path built under it as `StoragePaths.under` does.
fn fresh_install_config(root: &Path) -> (Config, Arc<FakeSecretStore>) {
    let secrets = Arc::new(FakeSecretStore::new());
    let config = config_in(&root.join("gatuno"), &secrets).expect("ok");
    (config, secrets)
}

#[test]
fn a_fresh_install_with_no_home_recovers_with_nothing_created() {
    let root = tempdir().expect("ok");
    let (config, _secrets) = fresh_install_config(root.path());

    run(&config).expect("recovery runs");

    assert!(!root.path().join("gatuno").exists());
    assert_eq!(listing(root.path()).expect("ok"), BTreeSet::new());
}

#[test]
fn the_start_after_a_fresh_install_recovery_reads_a_first_start_and_the_first_write_makes_the_home()
{
    let root = tempdir().expect("ok");
    let (config, _secrets) = fresh_install_config(root.path());
    run(&config).expect("recovery runs");

    let found = entry(&config).expect("bootstrap entry");
    assert_eq!(found.server, None);
    assert_eq!(found.landing, Landing::None);
    assert!(!root.path().join("gatuno").exists());

    BootstrapFile::new(&config)
        .update(|state| {
            state.server = ServerAddress::new(NEW).ok();
            Keep::Changed(())
        })
        .expect("the write creates the bootstrap directory");
    assert!(root.path().join("gatuno/boot/bootstrap.json").exists());
    run(&config).expect("recovery runs again");
}

#[test]
fn a_marker_with_the_home_gone_cannot_exist_and_recovery_changes_nothing() {
    // The bootstrap file lives inside the home, so with no home there is no marker to read:
    // the record reads as a first start and nothing is wiped or created.
    let home = home().expect("ok");
    let config = home.config.clone();
    std::fs::remove_dir_all(home.root().join("boot")).expect("ok");
    for name in ROOTS {
        std::fs::remove_dir_all(home.root().join(name)).expect("ok");
    }
    let before = listing(home.root()).expect("ok");

    run(&config).expect("recovery runs");

    assert_eq!(listing(home.root()).expect("ok"), before);
    assert!(!home.root().join("boot").exists());
}

#[test]
fn a_home_that_is_a_symlink_or_a_regular_file_is_refused() {
    let root = tempdir().expect("ok");
    let real = tempdir().expect("ok");
    let (config, _secrets) = fresh_install_config(root.path());
    std::os::unix::fs::symlink(real.path(), root.path().join("gatuno")).expect("ok");
    assert!(matches!(run(&config), Err(RecoveryError::InputOutput)));
    std::fs::remove_file(root.path().join("gatuno")).expect("ok");

    std::fs::write(root.path().join("gatuno"), b"file").expect("ok");
    assert!(matches!(run(&config), Err(RecoveryError::InputOutput)));
}

/// Recovery first, then the sign-out start step with the value the bootstrap entry read: a
/// server change and a pending sign-out clear can both be set.
fn recover_then_start(home: &Home) -> Result<ClearSessionPending, Box<dyn Error>> {
    finish(home, Script::default())?;
    let found = entry(&home.config)?;
    gatuno_app::sign_out::start(found.clear_session, &home.config)?;
    Ok(found.clear_session)
}

#[test]
fn a_server_change_and_a_pending_sign_out_clear_both_finish_in_the_start_order() {
    let home = home().expect("ok");

    let seen = recover_then_start(&home).expect("start");

    // Recovery adopts the marker and leaves the field alone, so the start step sees it.
    assert_eq!(seen, ClearSessionPending::Pending);
    let state = home.file().read().expect("ok");
    assert_eq!(state.server, Some(ServerAddress::new(NEW).expect("ok")));
    assert_eq!(state.marker, None);
    assert_eq!(state.shell_cleanup, ShellCleanup::Pending);
    assert_eq!(state.clear_session, ClearSessionPending::None);
    assert_wiped(&home);
    assert_eq!(home.secrets.entry_count(Owner::Preferences), 1);
}

#[test]
fn a_sign_out_clear_that_fails_after_recovery_keeps_the_field_and_the_new_server() {
    let home = home().expect("ok");
    finish(&home, Script::default()).expect("recovery");
    let found = entry(&home.config).expect("entry");
    home.secrets.fail_next_calls_transient(Owner::Session, 1);

    let started = gatuno_app::sign_out::start(found.clear_session, &home.config);

    assert!(started.is_err());
    let state = home.file().read().expect("ok");
    assert_eq!(state.clear_session, ClearSessionPending::Pending);
    assert_eq!(state.server, Some(ServerAddress::new(NEW).expect("ok")));
    gatuno_app::sign_out::start(found.clear_session, &home.config).expect("next start");
    assert_eq!(
        home.file().read().expect("ok").clear_session,
        ClearSessionPending::None
    );
}
