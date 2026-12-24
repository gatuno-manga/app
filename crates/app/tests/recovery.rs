//! Startup recovery and the whole-directory wipe (#552): temporary directories, the fake secret
//! store of the testkit, injected failures and an injected stop after every step.

#![cfg(test)]

use std::collections::BTreeSet;
use std::error::Error;
use std::io::{Error as IoError, ErrorKind, Result as IoResult};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_app::bootstrap::{
    BootstrapFile, Keep, Landing, MarkerLanding, ShellCleanup, State, entry,
};
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::recovery::{
    Cleanup, Flow, Operations, Outcome, Real, RecoveryError, Step, run, run_with,
};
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
}

impl Operations for Script {
    fn rename(&self, source: &Path, target: &Path) -> IoResult<()> {
        self.fail_rename
            .map_or_else(|| Real.rename(source, target), |kind| Err(kind.into()))
    }

    fn remove_tree(&self, path: &Path) -> IoResult<()> {
        blocked(self.fail_remove_of.as_deref(), path).map_or_else(|| Real.remove_tree(path), Err)
    }

    fn sync_directory(&self, path: &Path) -> IoResult<()> {
        Real.sync_directory(path)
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

/// A full disk for the one path the script names.
fn blocked(target: Option<&Path>, path: &Path) -> Option<IoError> {
    (target == Some(path)).then(|| ErrorKind::StorageFull.into())
}

fn run_script(home: &Home, script: Script) -> Result<Outcome, RecoveryError> {
    let operations: Arc<dyn Operations> = Arc::new(script);
    run_with(&home.config, &operations)
}

/// Runs to the end and waits for the sweep.
fn finish(home: &Home, script: Script) -> Outcomes {
    match run_script(home, script)? {
        Outcome::Finished(sweep) => {
            sweep.wait();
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

    for step in Step::ALL {
        assert_eq!(stopped_then_finished(step), expected, "{step:?}");
    }
}

#[test]
fn a_stop_in_the_middle_of_a_move_is_finished_too() {
    // The rename happened and the stale directory is back, as if the process died between a
    // rename and the next run's sweep: a trash already exists when the root moves again.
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
