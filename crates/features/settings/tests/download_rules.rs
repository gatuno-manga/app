//! The page of the download rules (`SET-C8`, `SET-R2`) over the real `gatuno-preferences`: on a
//! temporary directory, and over a settings text whose writes the test holds and fails.

#![cfg(test)]

use std::collections::VecDeque;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_preferences::domain::{SettingsText, SettingsTextError};
use gatuno_preferences::{
    BookType, DownloadNetwork, SecretProtected, Settings as Preferences, open,
};
use gatuno_settings::application::{Desk, DownloadRulesScreen, RulesWatch};
use gatuno_settings::domain::{RulesPhase, RulesState};
use gatuno_testkit::{FakeSecretStore, block_on};
use serde_json::Value;
use tempfile::TempDir;
use tokio::runtime::Handle;

const WIFI: DownloadNetwork = DownloadNetwork::WifiOnly;
const MOBILE: DownloadNetwork = DownloadNetwork::WifiAndMobile;
const MANGA: BookType = BookType::Manga;
const AWHILE: Duration = Duration::from_millis(100);

fn run<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

/// What the feature object keeps for its pages.
struct Feature(Arc<Desk>);

impl Feature {
    fn open_download_rules(&self) -> DownloadRulesScreen {
        DownloadRulesScreen::open(Arc::clone(&self.0))
    }
}

fn feature(preferences: &Arc<Preferences>) -> Feature {
    let desk = Desk::open(Arc::clone(preferences), Handle::current());
    Feature(Arc::new(desk))
}

fn on_disk(path: &Path) -> Arc<Preferences> {
    let secrets = Arc::new(FakeSecretStore::new());
    Arc::new(open(path.to_path_buf(), secrets))
}

fn file() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("dir");
    let path = dir.path().join("settings.json");
    (dir, path)
}

/// The first state that `found` accepts, as the stream tells it.
async fn arrives(
    mut watch: RulesWatch,
    found: impl Fn(&RulesState) -> bool + Send + Sync,
) -> RulesState {
    let mut now = watch.current();
    while !found(&now) {
        now = watch.changed().await.expect("the page is open");
    }
    now
}

/// Waits for a state that `found` accepts.
async fn until(
    page: &DownloadRulesScreen,
    found: impl Fn(&RulesState) -> bool + Send + Sync,
) -> RulesState {
    let arriving = arrives(page.watch(), found);
    let waited = tokio::time::timeout(Duration::from_secs(10), arriving).await;
    waited.expect("the state arrives")
}

fn manga(state: &RulesState) -> DownloadNetwork {
    state.shown.rules.get(MANGA)
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a page shows for manga, and the failures it counts.
fn told(page: &DownloadRulesScreen) -> (DownloadNetwork, u32) {
    let state = page.state();
    (manga(&state), state.failed_saves)
}

/// The rule of `book_type` in a settings text.
fn rule_in(text: &str, book_type: &str) -> Value {
    let file: Value = serde_json::from_str(text).expect("json");
    file["downloads"][book_type].clone()
}

/// The settings text of a test. A write waits until the test answers it.
#[derive(Debug)]
struct Held {
    text: Mutex<Option<String>>,
    answers: Mutex<Receiver<Result<(), SettingsTextError>>>,
    begun: Mutex<VecDeque<String>>,
}

type Answers = Sender<Result<(), SettingsTextError>>;

impl Held {
    fn begun(&self) -> usize {
        lock(&self.begun).len()
    }

    /// Whether any write that began holds `network` for `book_type`.
    fn ever_wrote(&self, book_type: &str, network: DownloadNetwork) -> bool {
        let wrote = |text: &String| rule_in(text, book_type) == network.as_wire();
        lock(&self.begun).iter().any(wrote)
    }
}

impl SettingsText for Held {
    fn read(&self) -> Result<Option<String>, SettingsTextError> {
        Ok(lock(&self.text).clone())
    }

    fn write(&self, text: &str) -> Result<(), SettingsTextError> {
        lock(&self.begun).push_back(text.to_owned());
        let answer = lock(&self.answers).recv();
        // A test that ended answers no more.
        answer.unwrap_or(Err(SettingsTextError))?;
        *lock(&self.text) = Some(text.to_owned());
        Ok(())
    }

    fn set_aside(&self, _: &str) -> Result<(), SettingsTextError> {
        Ok(())
    }
}

fn held() -> (Arc<Held>, Answers, Arc<Preferences>) {
    let (answers, received) = channel();
    let text = Arc::new(Held {
        text: Mutex::new(None),
        answers: Mutex::new(received),
        begun: Mutex::default(),
    });
    // No test here replaces the lock values, so the mark is never made.
    let mark = std::env::temp_dir().join("gatuno-no-such-directory/mark");
    let secrets = SecretProtected::new(Arc::new(FakeSecretStore::new()), mark);
    let store: Arc<dyn SettingsText> = Arc::<Held>::clone(&text);
    let preferences = Preferences::new(store, Arc::new(secrets));
    (text, answers, Arc::new(preferences))
}

async fn begin(text: &Held, count: usize) {
    while text.begun() < count {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits until `count` writes began.
async fn writes(text: &Held, count: usize) {
    let waited = tokio::time::timeout(Duration::from_secs(10), begin(text, count)).await;
    waited.expect("the write begins");
}

fn first_state() {
    let (_dir, path) = file();
    std::fs::write(&path, r#"{"downloads":{"manga":"wifi_and_mobile"}}"#).expect("file");
    let page = feature(&on_disk(&path)).open_download_rules();
    let state = page.state();
    assert_eq!(state.shown.phase, RulesPhase::Ready);
    assert_eq!(manga(&state), MOBILE);
    assert_eq!(state.shown.rules.get(BookType::Manhwa), WIFI);
}

#[test]
fn the_saved_rules_show_in_the_first_state() {
    run(async { first_state() });
}

async fn stored_by_type() {
    let (_dir, path) = file();
    let preferences = on_disk(&path);
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    let mut watched = preferences.downloads().subscribe();
    for book_type in [BookType::Manhwa, BookType::Other] {
        page.choose(book_type, MOBILE);
        // What `downloads` watches changes with nothing else called.
        let rules = watched.changed().await.expect("settings");
        assert_eq!(rules.get(book_type), MOBILE);
    }
    let reopened = on_disk(&path).downloads().get();
    let stored = BookType::ALL.map(|each| reopened.get(each));
    assert_eq!(stored, [WIFI, MOBILE, WIFI, WIFI, MOBILE]);
    assert_eq!(page.state().failed_saves, 0);
}

#[test]
fn each_type_is_stored_by_itself_and_read_at_the_next_start() {
    run(stored_by_type());
}

async fn shown_then_taken_back() {
    let (text, answers, preferences) = held();
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    page.choose(MANGA, MOBILE);
    assert_eq!(told(&page), (MOBILE, 0));
    writes(&text, 1).await;
    assert_eq!(preferences.downloads().get().get(MANGA), WIFI);

    answers.send(Err(SettingsTextError)).expect("waiting");

    until(&page, |state| state.failed_saves == 1).await;
    assert_eq!(told(&page), (WIFI, 1));
}

#[test]
fn a_choice_shows_before_its_write_ends_and_is_taken_back_when_it_fails() {
    run(shown_then_taken_back());
}

async fn asked_again() {
    let (text, answers, preferences) = held();
    let page = feature(&preferences).open_download_rules();
    page.choose(MANGA, MOBILE);
    answers.send(Err(SettingsTextError)).expect("open");
    until(&page, |state| state.failed_saves == 1).await;
    let mut saved = preferences.downloads().subscribe();
    page.choose(MANGA, MOBILE);
    answers.send(Ok(())).expect("open");
    let rules = saved.changed().await.expect("settings");
    assert_eq!((rules.get(MANGA), text.begun()), (MOBILE, 2));
    assert_eq!(told(&page), (MOBILE, 1));
}

#[test]
fn a_choice_that_was_not_saved_can_be_made_again() {
    run(asked_again());
}

async fn disk_fails() {
    let (dir, _) = file();
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "a file, not a directory").expect("file");
    let page = feature(&on_disk(&blocker.join("settings.json"))).open_download_rules();
    page.choose(MANGA, MOBILE);
    let after = until(&page, |state| state.failed_saves == 1).await;
    assert_eq!(
        (after.shown.phase, manga(&after)),
        (RulesPhase::Ready, WIFI)
    );
}

#[test]
fn a_write_that_fails_on_the_disk_takes_the_choice_back() {
    run(disk_fails());
}

async fn late_failure() {
    let (text, answers, preferences) = held();
    // Saved: mobile. The first choice asks for Wi-Fi, the second for mobile again.
    answers.send(Ok(())).expect("open");
    preferences.set_download_rule(MANGA, MOBILE).expect("saved");
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    page.choose(MANGA, WIFI);
    writes(&text, 2).await;
    page.choose(MANGA, MOBILE);

    answers.send(Err(SettingsTextError)).expect("waiting");
    writes(&text, 3).await;

    assert_eq!(told(&page), (MOBILE, 0));
    answers.send(Ok(())).expect("waiting");
    tokio::time::sleep(AWHILE).await;
    assert_eq!(told(&page), (MOBILE, 0));
    assert_eq!(preferences.downloads().get().get(MANGA), MOBILE);
}

#[test]
fn a_late_failure_of_the_first_choice_leaves_the_second_and_says_nothing() {
    run(late_failure());
}

async fn quick_choices() {
    let (text, answers, preferences) = held();
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    let book = |state: &RulesState| state.shown.rules.get(BookType::Book);
    // Its write begins and is held, so the ones of manga wait.
    page.choose(BookType::Book, MOBILE);
    writes(&text, 1).await;
    page.choose(MANGA, MOBILE);
    page.choose(MANGA, WIFI);
    assert_eq!((told(&page), book(&page.state())), ((WIFI, 0), MOBILE));
    answers.send(Ok(())).expect("waiting");
    writes(&text, 2).await;
    // The write of another choice does not flip the one that waits.
    assert_eq!((told(&page), book(&page.state())), ((WIFI, 0), MOBILE));
    let mut saved = preferences.downloads().subscribe();
    answers.send(Ok(())).expect("waiting");
    let rules = saved.changed().await.expect("settings");
    assert_eq!(
        (rules.get(MANGA), rules.get(BookType::Book)),
        (WIFI, MOBILE)
    );
    assert!(
        !text.ever_wrote("manga", MOBILE),
        "a replaced choice was stored"
    );
}

#[test]
fn the_last_of_quick_choices_is_the_only_one_stored() {
    run(quick_choices());
}

async fn both_fail() {
    let (text, answers, preferences) = held();
    answers.send(Ok(())).expect("open");
    preferences.set_download_rule(MANGA, MOBILE).expect("saved");
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    page.choose(MANGA, WIFI);
    writes(&text, 2).await;
    page.choose(MANGA, MOBILE);
    page.choose(MANGA, WIFI);
    // The one in the middle was replaced before its write began.
    for _ in 0..2 {
        answers.send(Err(SettingsTextError)).expect("waiting");
    }
    let after = until(&page, |state| state.failed_saves > 0).await;
    assert_eq!((manga(&after), after.failed_saves), (MOBILE, 1));
}

#[test]
fn when_both_quick_choices_fail_the_saved_rule_shows_and_one_failure_is_told() {
    run(both_fail());
}

async fn two_pages() {
    let (text, answers, preferences) = held();
    let feature = feature(&preferences);
    let (asks, other) = (feature.open_download_rules(), feature.open_download_rules());
    let mut seen = other.watch();
    asks.choose(MANGA, MOBILE);
    let next = seen.changed().await.expect("open");
    assert_eq!((manga(&next), told(&other)), (MOBILE, (MOBILE, 0)));
    // A page opened now shows the choice that is not stored yet.
    let late = feature.open_download_rules();
    assert_eq!(told(&late), (MOBILE, 0));
    writes(&text, 1).await;
    answers.send(Err(SettingsTextError)).expect("waiting");
    until(&asks, |state| state.failed_saves == 1).await;
    let all = [told(&asks), told(&other), told(&late)];
    assert_eq!(all, [(WIFI, 1), (WIFI, 0), (WIFI, 0)]);
}

#[test]
fn two_open_pages_show_the_same_and_only_the_one_that_asked_tells_the_failure() {
    run(two_pages());
}

async fn closed_page() {
    let (text, answers, preferences) = held();
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    page.choose(MANGA, MOBILE);
    writes(&text, 1).await;
    let mut watch = page.watch();
    drop(page);
    assert_eq!(watch.changed().await, None);
    let mut saved = preferences.downloads().subscribe();
    answers.send(Ok(())).expect("waiting");
    let rules = saved.changed().await.expect("settings");
    assert_eq!(rules.get(MANGA), MOBILE);
}

#[test]
fn a_page_that_closes_ends_its_watch_and_its_choice_is_still_stored() {
    run(closed_page());
}

async fn never_waits() {
    let (text, answers, preferences) = held();
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    page.choose(MANGA, MOBILE);
    writes(&text, 1).await;
    // The write holds the lock of the settings and does not end; the main thread goes on.
    let calls = tokio::task::spawn_blocking(move || {
        page.choose(BookType::Book, MOBILE);
        let more = feature.open_download_rules();
        more.state().shown.rules.get(BookType::Book)
    });
    let shown = tokio::time::timeout(Duration::from_secs(10), calls).await;
    let shown = shown.expect("a command waited for the disk");
    assert_eq!(shown.expect("joined"), MOBILE);
    drop(answers);
}

#[test]
fn a_choice_does_not_wait_for_a_write_that_holds_the_settings() {
    run(never_waits());
}

async fn changed_elsewhere() {
    let (_dir, path) = file();
    let preferences = on_disk(&path);
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    preferences.set_download_rule(MANGA, MOBILE).expect("saved");
    until(&page, |state| manga(state) == MOBILE).await;
}

/// On a runtime of one thread the task of the desk has not started when the rule changes.
async fn changed_before_the_task() {
    let (_dir, path) = file();
    let preferences = on_disk(&path);
    let page = feature(&preferences).open_download_rules();
    let mut watch = page.watch();
    preferences.set_download_rule(MANGA, MOBILE).expect("saved");
    let next = tokio::time::timeout(Duration::from_secs(10), watch.changed()).await;
    let next = next.expect("the change shows").expect("open");
    assert_eq!(manga(&next), MOBILE);
}

#[test]
fn a_rule_changed_before_the_desk_starts_to_follow_shows() {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_time().build().expect("runtime");
    runtime.block_on(changed_before_the_task());
}

#[test]
fn a_rule_changed_elsewhere_shows() {
    run(changed_elsewhere());
}

/// A choice made once the file was read is stored beside the rule the file had.
async fn stores_after_reading(page: &DownloadRulesScreen, preferences: &Preferences, path: &Path) {
    let mut saved = preferences.downloads().subscribe();
    page.choose(BookType::Book, MOBILE);
    let rules = saved.changed().await.expect("settings");
    assert_eq!(
        (rules.get(MANGA), rules.get(BookType::Book)),
        (MOBILE, MOBILE)
    );
    let stored = on_disk(path).downloads().get();
    assert_eq!(stored, rules);
}

async fn unread_file() {
    let (dir, path) = file();
    // A link to a directory where the file belongs: it exists, and reading it fails.
    std::os::unix::fs::symlink(dir.path(), &path).expect("link");
    let preferences = on_disk(&path);
    let feature = feature(&preferences);
    let page = feature.open_download_rules();
    assert_eq!(page.state().shown.phase, RulesPhase::Loading);
    page.choose(BookType::Book, MOBILE);
    assert_eq!(page.state().shown.rules.get(BookType::Book), WIFI);

    // In one step: the page reads meanwhile, and no file at all would read as the defaults.
    let whole = dir.path().join("whole.json");
    std::fs::write(&whole, r#"{"downloads":{"manga":"wifi_and_mobile"}}"#).expect("file");
    std::fs::rename(&whole, &path).expect("replaced");

    let ready = until(&page, |state| state.shown.phase == RulesPhase::Ready).await;
    assert_eq!(manga(&ready), MOBILE);
    assert_eq!(ready.shown.rules.get(BookType::Book), WIFI);
    assert_eq!(ready.failed_saves, 0);
    stores_after_reading(&page, &preferences, &path).await;
}

#[test]
fn choices_wait_for_a_file_that_could_not_be_read_and_the_page_reads_it_again() {
    run(unread_file());
}
