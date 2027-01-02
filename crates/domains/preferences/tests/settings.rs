//! The settings file and the typed values, on a temporary directory (#420).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Barrier};
use std::task::{Context, Poll, Waker};
use std::thread::ScopedJoinHandle;

use gatuno_preferences::domain::{SettingsText, SettingsTextError};
use gatuno_preferences::{
    BookType, DownloadNetwork, FileState, PreferencesError, SecretProtected, SensitiveContent,
    Settings, SettingsFile, Theme, Watch, open,
};
use gatuno_testkit::FakeSecretStore;
use serde_json::Value;
use tempfile::TempDir;

fn fresh() -> Result<(TempDir, PathBuf, Settings), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let path = dir.path().join("settings.json");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    Ok((dir, path, settings))
}

fn json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The change the watch has ready, without waiting: `None` when nothing changed.
fn ready<T: Clone + Send + Sync>(watch: &mut Watch<T>) -> Option<T> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(watch.changed()).poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => None,
    }
}

#[test]
fn a_missing_file_gives_the_defaults() {
    let (_dir, _path, settings) = fresh().expect("ok");
    assert_eq!(settings.theme().get(), Theme::System);
    assert_eq!(settings.sensitive_content().get(), SensitiveContent::Hidden);
    assert_eq!(
        settings.downloads().get().get(BookType::Manga),
        DownloadNetwork::WifiOnly
    );
}

#[test]
fn a_value_persists_across_a_reopen() {
    let (_dir, path, settings) = fresh().expect("ok");
    settings.set_theme(Theme::Light).expect("ok");
    settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("ok");
    settings
        .set_download_rule(BookType::Manhwa, DownloadNetwork::WifiAndMobile)
        .expect("ok");
    let reopened = open(path, Arc::new(FakeSecretStore::new()));
    assert_eq!(reopened.theme().get(), Theme::Light);
    assert_eq!(reopened.sensitive_content().get(), SensitiveContent::Shown);
    let rules = reopened.downloads().get();
    assert_eq!(rules.get(BookType::Manhwa), DownloadNetwork::WifiAndMobile);
    assert_eq!(rules.get(BookType::Manga), DownloadNetwork::WifiOnly);
}

#[test]
fn the_first_write_stamps_version_one() {
    let (_dir, path, settings) = fresh().expect("ok");
    settings.set_theme(Theme::Dark).expect("ok");
    assert_eq!(json(&path).expect("ok")["version"], 1);
}

#[test]
fn a_late_subscriber_sees_the_current_value_and_a_change_wakes_it() {
    let (_dir, _path, settings) = fresh().expect("ok");
    settings.set_theme(Theme::Dark).expect("ok");
    let mut late = settings.theme().subscribe();
    assert_eq!(late.current(), Theme::Dark);
    settings.set_theme(Theme::Light).expect("ok");
    assert_eq!(ready(&mut late), Some(Theme::Light));
}

#[test]
fn an_unknown_theme_value_reads_as_system() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(&path, r#"{"version":1,"appearance":{"theme":"sepia"}}"#).expect("ok");
    let settings = open(path, Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::System);
}

#[test]
fn a_corrupt_file_reads_as_defaults_and_the_next_write_replaces_it() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(&path, "{ not json").expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::System);
    settings.set_theme(Theme::Dark).expect("ok");
    assert_eq!(json(&path).expect("ok")["appearance"]["theme"], "dark");
}

#[test]
fn a_missing_value_does_not_discard_the_others() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"version":1,"content":{"sensitive_content":"shown"}}"#,
    )
    .expect("ok");
    let settings = open(path, Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.sensitive_content().get(), SensitiveContent::Shown);
    assert_eq!(settings.theme().get(), Theme::System);
}

#[test]
fn an_unknown_field_and_value_survive_a_rewrite() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"version":1,"future":{"a":1},"appearance":{"theme":"sepia","accent":"red"}}"#,
    )
    .expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("ok");
    let after = json(&path).expect("ok");
    assert_eq!(after["future"]["a"], 1);
    assert_eq!(after["appearance"]["theme"], "sepia");
    assert_eq!(after["appearance"]["accent"], "red");
    assert_eq!(after["content"]["sensitive_content"], "shown");
}

#[test]
fn a_higher_version_is_read_by_the_same_rule_and_not_lowered() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"version":7,"appearance":{"theme":"dark"},"later":true}"#,
    )
    .expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::Dark);
    settings.set_theme(Theme::Light).expect("ok");
    let after = json(&path).expect("ok");
    assert_eq!(after["version"], 7);
    assert_eq!(after["later"], true);
}

#[test]
fn the_version_one_fixture_reads_to_its_values() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/settings_v1.json"),
        &path,
    )
    .expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::Dark);
    assert_eq!(settings.sensitive_content().get(), SensitiveContent::Shown);
    let rules = settings.downloads().get();
    assert_eq!(rules.get(BookType::Book), DownloadNetwork::WifiAndMobile);
    assert_eq!(rules.get(BookType::Manhua), DownloadNetwork::WifiOnly);
    settings.set_theme(Theme::System).expect("ok");
    assert_eq!(json(&path).expect("ok")["version"], 1);
}

#[test]
fn a_failed_write_restores_the_previous_value_and_returns_a_typed_error() {
    let dir = TempDir::new().expect("ok");
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "a file, not a directory").expect("ok");
    let settings = open(
        blocker.join("settings.json"),
        Arc::new(FakeSecretStore::new()),
    );
    let mut watcher = settings.theme().subscribe();
    assert_eq!(
        settings.set_theme(Theme::Dark),
        Err(PreferencesError::FileWrite)
    );
    assert_eq!(settings.theme().get(), Theme::System);
    assert_eq!(ready(&mut watcher), None);
    assert_eq!(watcher.current(), Theme::System);
}

#[test]
fn a_kill_between_the_temporary_write_and_the_rename_leaves_the_old_file() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(&path, r#"{"version":1,"appearance":{"theme":"dark"}}"#).expect("ok");
    let temp = SettingsFile::new(path.clone()).temp_path();
    std::fs::write(&temp, r#"{"version":1,"appearan"#).expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::Dark);
    settings.set_theme(Theme::Light).expect("ok");
    assert_eq!(json(&path).expect("ok")["appearance"]["theme"], "light");
    assert!(!temp.exists());
}

#[test]
fn an_unreadable_file_is_never_overwritten() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    // A directory where the file belongs: it exists, and reading it fails (not "not found").
    std::fs::create_dir(&path).expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::System);
    assert_eq!(
        settings.set_theme(Theme::Dark),
        Err(PreferencesError::FileUnreadable)
    );
    assert!(path.is_dir());
    assert_eq!(settings.theme().get(), Theme::System);
}

#[test]
fn a_file_that_becomes_readable_is_read_before_the_first_write() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::create_dir(&path).expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert!(settings.set_theme(Theme::Dark).is_err());
    std::fs::remove_dir(&path).expect("ok");
    std::fs::write(&path, r#"{"content":{"sensitive_content":"shown"}}"#).expect("ok");
    settings.set_theme(Theme::Light).expect("ok");
    let stored = json(&path).expect("ok");
    assert_eq!(stored["content"]["sensitive_content"], "shown");
    assert_eq!(stored["appearance"]["theme"], "light");
    assert_eq!(settings.sensitive_content().get(), SensitiveContent::Shown);
}

#[test]
fn a_corrupt_file_is_copied_aside_before_the_first_write_replaces_it() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(&path, "{ not json").expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    assert_eq!(settings.theme().get(), Theme::System);
    let aside = dir.path().join("settings.json.corrupt");
    assert!(!aside.exists());
    settings.set_theme(Theme::Dark).expect("ok");
    assert_eq!(std::fs::read_to_string(&aside).expect("ok"), "{ not json");
    assert_eq!(json(&path).expect("ok")["appearance"]["theme"], "dark");
}

#[test]
fn a_file_that_becomes_readable_is_read_again_on_demand() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::create_dir(&path).expect("ok");
    let settings = open(path.clone(), Arc::new(FakeSecretStore::new()));
    let mut state = settings.file_state().subscribe();
    assert_eq!(state.current(), FileState::Unread);
    assert_eq!(settings.read_again(), Err(PreferencesError::FileUnreadable));
    assert_eq!(ready(&mut state), None);
    std::fs::remove_dir(&path).expect("ok");
    std::fs::write(&path, r#"{"downloads":{"book":"wifi_and_mobile"}}"#).expect("ok");
    settings.read_again().expect("ok");
    assert_eq!(ready(&mut state), Some(FileState::Read));
    let rule = settings.downloads().get().get(BookType::Book);
    assert_eq!(rule, DownloadNetwork::WifiAndMobile);
}

#[test]
fn a_missing_and_a_corrupt_file_count_as_read() {
    let (_dir, path, settings) = fresh().expect("ok");
    assert_eq!(settings.file_state().get(), FileState::Read);
    std::fs::write(&path, "{ not json").expect("ok");
    let corrupt = open(path, Arc::new(FakeSecretStore::new()));
    assert_eq!(corrupt.file_state().get(), FileState::Read);
}

/// A settings text that keeps nothing.
#[derive(Debug)]
struct InMemory;

impl SettingsText for InMemory {
    fn read(&self) -> Result<Option<String>, SettingsTextError> {
        Ok(None)
    }

    fn write(&self, _: &str) -> Result<(), SettingsTextError> {
        Ok(())
    }

    fn set_aside(&self, _: &str) -> Result<(), SettingsTextError> {
        Ok(())
    }
}

/// Stores the rule of one type once every thread is at `line`.
fn store_at(
    line: &Barrier,
    settings: &Settings,
    rule: (BookType, DownloadNetwork),
) -> Result<(), PreferencesError> {
    line.wait();
    settings.set_download_rule(rule.0, rule.1)
}

/// One thread for each book type, released together; answers the rules published then.
fn all_at_once(settings: &Settings, network: DownloadNetwork) -> [DownloadNetwork; 5] {
    let line = &Barrier::new(BookType::ALL.len());
    std::thread::scope(|scope| {
        let start = |each| scope.spawn(move || store_at(line, settings, (each, network)));
        let stored = BookType::ALL.map(start).map(ScopedJoinHandle::join);
        assert!(stored.iter().all(|end| matches!(end, Ok(Ok(())))));
    });
    let rules = settings.downloads().get();
    BookType::ALL.map(|each| rules.get(each))
}

#[test]
fn rules_of_several_types_written_at_once_are_all_published() {
    // Many rounds: the threads must meet between a write and its publishing. In memory: with the
    // disk between two writes they hardly ever do.
    let dir = TempDir::new().expect("directory");
    let mark = dir.path().join("mark");
    let secrets = SecretProtected::new(Arc::new(FakeSecretStore::new()), mark);
    let settings = Settings::new(Arc::new(InMemory), Arc::new(secrets));
    let networks = [DownloadNetwork::WifiAndMobile, DownloadNetwork::WifiOnly];
    for network in networks.into_iter().cycle().take(10_000) {
        assert_eq!(all_at_once(&settings, network), [network; 5]);
    }
}
