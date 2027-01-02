//! The reading history (#132) over the real parts.

use std::time::Duration;

use gatuno_home::LatestScreen;
use gatuno_home::domain::{Latest, LatestMore, LatestPhase, LatestPlace, LatestRead, Viewer};
use gatuno_http::Reachability;
use gatuno_preferences::SensitiveContent;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, Respond, ResponseTemplate};
use gatuno_testkit::{HttpMock, RefusedPort, recorded_with};
use serde_json::{Value, json};

use super::common::{
    ADA, BOB, Kept, Rig, book, book_json, fail_by_ids, named, row_requests, run, safe,
    serve_by_ids, serve_by_ids_after, serve_details, server,
};
use super::scripted::quiet;

const BATCH: &str = "/chapters/batch/data";

fn rig_for(uri: &str) -> Rig {
    Rig::over(uri, &Kept::new(SensitiveContent::Shown))
}

/// The chapter entity of `chapter`, whose last digits are its number and its book.
fn chapter_of(chapter: &str) -> Value {
    let (_, digits) = chapter.rsplit_once('-').expect("shaped");
    let number: u32 = digits.parse().expect("number");
    let fields = json!({"id": chapter, "bookId": book(number).as_str(),
                        "index": format!("{number}.00000")});
    recorded_with("chapter-images", &fields).expect("recorded")
}

/// The server's chapters: the one asked for by the id of chapter `n` has the number `n` and is of
/// book `n`.
struct Chapters;

impl Respond for Chapters {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let ids: Vec<String> = serde_json::from_slice(&request.body).expect("ids");
        let found: Vec<Value> = ids.iter().map(|each| chapter_of(each)).collect();
        ResponseTemplate::new(200).set_body_json(found)
    }
}

async fn serve_chapters(api: &HttpMock) {
    let mock = Mock::given(method("POST")).and(path(BATCH));
    mock.respond_with(Chapters).mount(api.server()).await;
}

/// A server with the books 1 to 40 and their chapters, and a device on it.
async fn started() -> (HttpMock, Rig) {
    let api = server().await;
    serve_by_ids(&api, &safe(1, 40)).await;
    serve_chapters(&api).await;
    let rig = rig_for(&api.uri());
    (api, rig)
}

async fn until(screen: &LatestScreen, wanted: fn(&Latest) -> bool) -> Latest {
    let found = tokio::time::timeout(Duration::from_secs(10), reached(screen, wanted)).await;
    found.unwrap_or_else(|_| panic!("the state comes; it is {:?}", screen.state()))
}

async fn reached(screen: &LatestScreen, wanted: fn(&Latest) -> bool) -> Latest {
    let mut states = screen.watch();
    let mut state = states.current();
    while !wanted(&state) {
        state = states.changed().await.expect("the screen is alive");
    }
    state
}

fn shown(state: &Latest) -> bool {
    state.phase == LatestPhase::Shown
}

/// Every entry has its title and its number.
fn complete(state: &Latest) -> bool {
    let full = |read: &LatestRead| read.title.is_some() && read.number.is_some();
    shown(state) && state.reads.iter().all(full)
}

fn titles(state: &Latest) -> Vec<String> {
    let title = |read: &LatestRead| read.title.clone().unwrap_or_default();
    state.reads.iter().map(title).collect()
}

fn is_empty(state: &Latest) -> bool {
    state.phase == LatestPhase::Empty
}

fn both(state: &Latest) -> bool {
    complete(state) && state.reads.len() == 2
}

fn all_25(state: &Latest) -> bool {
    complete(state) && state.reads.len() == 25
}

fn reread(state: &Latest) -> bool {
    titles(state) == named(&[1, 2])
}

fn is_bobs(state: &Latest) -> bool {
    complete(state) && titles(state) == named(&[8])
}

fn read_books(rig: &Rig, numbers: std::ops::RangeInclusive<u32>) {
    numbers.for_each(|number| rig.read(number, number));
}

async fn asked(api: &HttpMock) {
    while row_requests(api).await.is_empty() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn batches(api: &HttpMock) -> usize {
    api.requests_to(BATCH).await.len()
}

#[test]
fn what_is_not_stored_comes_in_one_request_for_the_books_and_one_for_the_chapters() {
    run(async {
        let (api, rig) = started().await;
        rig.sign_in(ADA);
        read_books(&rig, 1..=3);
        let screen = rig.home.open_latest_reads();

        let state = until(&screen, complete).await;

        assert_eq!(titles(&state), named(&[3, 2, 1]));
        let numbers: Vec<_> = state.reads.iter().filter_map(|read| read.number).collect();
        assert_eq!(numbers, [3.0, 2.0, 1.0]);
        assert_eq!(state.reads[0].place, LatestPlace::Page { number: 2 });
        assert_eq!(state.viewer, Viewer::Account);
        assert_eq!(row_requests(&api).await.len(), 1);
        assert_eq!(batches(&api).await, 1);
        // Both are stored now: another screen asks nothing.
        let again = until(&rig.home.open_latest_reads(), complete).await;
        assert_eq!(again.reads, state.reads);
        assert_eq!(row_requests(&api).await.len(), 1);
        assert_eq!(batches(&api).await, 1);
    });
}

#[test]
fn the_sensitive_content_setting_does_not_filter_the_history() {
    run(async {
        let api = server().await;
        let violent = [7, 5].map(|number| book_json(number, &["violence"]));
        serve_by_ids(&api, &violent).await;
        serve_chapters(&api).await;
        let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
        rig.sign_in(ADA);
        rig.read(5, 5);
        rig.read(7, 7);

        let state = until(&rig.home.open_latest_reads(), both).await;

        assert_eq!(titles(&state), named(&[7, 5]));
    });
}

#[test]
fn a_guest_has_the_history_of_the_device_and_an_empty_one_says_so() {
    run(async {
        let (_api, rig) = started().await;
        let empty = until(&rig.home.open_latest_reads(), is_empty).await;
        assert_eq!((empty.viewer, empty.more), (Viewer::Guest, LatestMore::End));
        rig.read(1, 1);

        let state = until(&rig.home.open_latest_reads(), complete).await;

        assert_eq!((state.viewer, titles(&state)), (Viewer::Guest, named(&[1])));
    });
}

/// ADA read the books 1 and 2, the device saved the first, and then it starts with no server.
async fn read_and_away() -> (Rig, RefusedPort) {
    let api = server().await;
    let kept = Kept::new(SensitiveContent::Shown);
    let online = Rig::over(&api.uri(), &kept);
    online.sign_in(ADA);
    serve_details(&api, &book_json(1, &[])).await;
    online.see(1).await;
    online.read(1, 1);
    online.read(2, 2);
    let port = RefusedPort::bind().expect("port");
    let rig = Rig::over(&port.uri(), &kept);
    rig.sign_in(ADA);
    (rig, port)
}

#[test]
fn offline_it_shows_what_is_saved_and_asks_again_when_the_server_is_back() {
    run(async {
        let (rig, port) = read_and_away().await;
        let screen = rig.home.open_latest_reads();

        let away = until(&screen, says_not_saved).await;
        quiet().await;

        assert_eq!(titles(&away), [String::new(), "Book 1".to_owned()]);
        assert!(away.reads.iter().all(|read| read.number.is_none()));
        rig.http.set_reachability(Reachability::Unreachable);
        quiet().await;
        let api = HttpMock::start_on(port).await.expect("the port listens");
        serve_by_ids(&api, &safe(1, 2)).await;
        serve_chapters(&api).await;
        rig.http.set_reachability(Reachability::Reachable);

        let back = until(&screen, complete).await;

        assert_eq!(titles(&back), named(&[2, 1]));
    });
}

#[test]
fn an_error_of_the_server_is_not_asked_again_when_it_is_reachable() {
    run(async {
        let api = server().await;
        fail_by_ids(&api, 500).await;
        serve_chapters(&api).await;
        let rig = rig_for(&api.uri());
        rig.read(1, 1);
        let screen = rig.home.open_latest_reads();
        until(&screen, shown).await;
        quiet().await;
        let asked = row_requests(&api).await.len();

        rig.http.set_reachability(Reachability::Unreachable);
        quiet().await;
        rig.http.set_reachability(Reachability::Reachable);
        quiet().await;

        assert_eq!(row_requests(&api).await.len(), asked);
        assert_eq!(screen.state().reads[0].title, None);
        // The retry of the user asks again.
        screen.retry();
        quiet().await;
        assert_eq!(row_requests(&api).await.len(), asked + 1);
    });
}

#[test]
fn a_book_the_server_does_not_let_the_user_see_has_no_entry() {
    run(async {
        let api = server().await;
        serve_by_ids(&api, &safe(1, 1)).await;
        serve_chapters(&api).await;
        let rig = rig_for(&api.uri());
        rig.read(1, 1);
        rig.read(9, 9);

        let state = until(&rig.home.open_latest_reads(), complete).await;

        assert_eq!(titles(&state), named(&[1]));
    });
}

#[test]
fn while_it_is_not_shown_a_save_reads_nothing_and_it_is_read_when_shown() {
    run(async {
        let (api, rig) = started().await;
        rig.read(1, 1);
        let screen = rig.home.open_latest_reads();
        until(&screen, complete).await;
        screen.hidden();
        quiet().await;

        rig.read(2, 2);
        quiet().await;

        assert_eq!(titles(&screen.state()), named(&[1]));
        assert_eq!(batches(&api).await, 1);
        screen.shown();
        let state = until(&screen, both).await;
        assert_eq!(titles(&state), named(&[2, 1]));
    });
}

#[test]
fn a_save_while_it_is_shown_moves_the_entry_to_the_top() {
    run(async {
        let (_api, rig) = started().await;
        rig.read(1, 1);
        rig.read(2, 2);
        let screen = rig.home.open_latest_reads();
        until(&screen, complete).await;
        tokio::time::sleep(Duration::from_millis(5)).await;

        rig.read(1, 1);

        let state = until(&screen, reread).await;
        assert_eq!(state.reads.len(), 2);
    });
}

#[test]
fn older_entries_come_when_asked() {
    run(async {
        let kept = Kept::new(SensitiveContent::Shown);
        let api = server().await;
        serve_by_ids(&api, &safe(1, 40)).await;
        serve_chapters(&api).await;
        let rig = Rig::over(&api.uri(), &kept);
        read_books(&rig, 1..=25);
        // A page ends with a whole day, and all of these are of today.
        days_apart(&kept);
        let screen = rig.home.open_latest_reads();
        let first = until(&screen, complete).await;
        assert_eq!((first.reads.len(), first.more), (20, LatestMore::Older));

        screen.older();

        let all = until(&screen, all_25).await;
        assert_eq!(all.more, LatestMore::End);
        assert_eq!(titles(&all).first(), Some(&"Book 25".to_owned()));
        assert_eq!(titles(&all).last(), Some(&"Book 1".to_owned()));
    });
}

/// Puts the read of chapter `n` of 25 as many days before today as it is older.
fn days_apart(kept: &Kept) {
    let sql = "UPDATE progress_entries SET read_at = read_at - \
               (25 - CAST(substr(chapter_id, 25) AS INTEGER)) * 86400000";
    let connection = kept.database.connection();
    let changed = connection.execute(sql, []);
    drop(connection);
    assert_eq!(changed.expect("days"), 25);
}

#[test]
fn another_user_gets_none_of_the_entries_of_the_one_before() {
    run(async {
        let (api, rig) = started().await;
        rig.sign_in(BOB);
        rig.read(8, 8);
        rig.sign_in(ADA);
        rig.read(7, 7);
        let screen = rig.home.open_latest_reads();
        assert_eq!(titles(&until(&screen, complete).await), named(&[7]));

        rig.sign_in(BOB);

        let state = until(&screen, is_bobs).await;
        assert_eq!(state.reads.len(), 1);
        drop(api);
    });
}

#[test]
fn an_answer_for_the_user_before_is_dropped() {
    run(async {
        let api = server().await;
        serve_by_ids_after(&api, &safe(7, 8), Duration::from_millis(500)).await;
        serve_chapters(&api).await;
        let rig = rig_for(&api.uri());
        rig.sign_in(ADA);
        rig.read(7, 7);
        let screen = rig.home.open_latest_reads();
        asked(&api).await;

        rig.sign_out();
        tokio::time::sleep(Duration::from_millis(700)).await;

        let state = screen.state();
        assert_eq!(
            (state.viewer, state.phase),
            (Viewer::Guest, LatestPhase::Empty)
        );
        assert!(rig.content.book(&book(7)).expect("store").is_none());
    });
}

/// On one thread the task of the screen cannot run between the sign-out and the read of the state.
#[test]
fn the_state_read_right_after_a_sign_out_has_no_entry_of_the_user() {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().expect("runtime");
    runtime.block_on(async {
        let (_api, rig) = started().await;
        rig.sign_in(ADA);
        rig.read(1, 1);
        let screen = rig.home.open_latest_reads();
        until(&screen, complete).await;

        rig.sign_out();

        assert_eq!(screen.state(), Latest::loading(Viewer::Guest));
    });
}

#[test]
fn a_closed_screen_follows_nothing() {
    run(async {
        let (_api, rig) = started().await;
        rig.read(1, 1);
        let screen = rig.home.open_latest_reads();
        let before = until(&screen, complete).await;

        screen.close();
        rig.read(2, 2);
        screen.shown();
        quiet().await;

        assert_eq!(screen.state(), before);
    });
}

/// Every state of `screen` until `wanted`, that one included.
async fn states_until(screen: &LatestScreen, wanted: fn(&Latest) -> bool) -> Vec<Latest> {
    let mut watch = screen.watch();
    let mut states = vec![watch.current()];
    while !states.last().is_some_and(wanted) {
        let next = tokio::time::timeout(Duration::from_secs(10), watch.changed()).await;
        states.push(next.expect("the state comes").expect("the screen is alive"));
    }
    states
}

fn says_not_saved(state: &Latest) -> bool {
    state.reads.iter().any(|read| read.title.is_none())
}

fn has_book_9(state: &Latest) -> bool {
    state.reads.iter().any(|read| read.book_id == book(9))
}

/// A slow server with book 1 and not book 9, both read and neither saved.
async fn slow_for_two_unsaved() -> (HttpMock, Rig) {
    let api = server().await;
    serve_by_ids_after(&api, &safe(1, 1), Duration::from_millis(300)).await;
    serve_chapters(&api).await;
    let rig = rig_for(&api.uri());
    rig.read(1, 1);
    rig.read(9, 9);
    (api, rig)
}

#[test]
fn while_a_book_is_asked_for_no_entry_says_it_is_not_saved_or_shows_a_hidden_one() {
    run(async {
        let (_api, rig) = slow_for_two_unsaved().await;

        let states = states_until(&rig.home.open_latest_reads(), complete).await;

        assert!(!states.iter().any(says_not_saved), "{states:?}");
        assert!(!states.iter().any(has_book_9), "{states:?}");
        assert!(states.iter().all(|each| each.phase != LatestPhase::Empty));
    });
}

#[test]
fn coming_back_to_the_page_asks_again_for_what_got_no_answer() {
    run(async {
        let api = server().await;
        fail_by_ids(&api, 500).await;
        serve_chapters(&api).await;
        let rig = rig_for(&api.uri());
        rig.read(1, 1);
        let screen = rig.home.open_latest_reads();
        until(&screen, says_not_saved).await;
        api.reset().await.expect("reset");
        serve_by_ids_after(&api, &safe(1, 1), Duration::from_millis(300)).await;
        serve_chapters(&api).await;

        screen.shown();

        let states = states_until(&screen, complete).await;
        // The entry stays, with its note, until the answer.
        assert!(
            states.iter().all(|each| each.reads.len() == 1),
            "{states:?}"
        );
    });
}

/// Books 1 to 20 read today, books 41 to 65, which the server does not have, each on a day before,
/// and book 30 before all of them.
fn read_with_hidden_days(rig: &Rig, kept: &Kept) {
    read_books(rig, 1..=20);
    read_books(rig, 30..=30);
    read_books(rig, 41..=65);
    let sql = "UPDATE progress_entries SET read_at = read_at - 86400000 * \
               CASE WHEN CAST(substr(chapter_id, 25) AS INTEGER) > 40 \
                    THEN CAST(substr(chapter_id, 25) AS INTEGER) - 40 \
                    WHEN CAST(substr(chapter_id, 25) AS INTEGER) = 30 THEN 100 ELSE 0 END";
    execute(kept, sql);
}

fn execute(kept: &Kept, sql: &str) {
    let connection = kept.database.connection();
    let changed = connection.execute(sql, []);
    drop(connection);
    changed.expect("the rows");
}

async fn kept_rig() -> (HttpMock, Rig, Kept) {
    let kept = Kept::new(SensitiveContent::Shown);
    let api = server().await;
    serve_by_ids(&api, &safe(1, 40)).await;
    serve_chapters(&api).await;
    let rig = Rig::over(&api.uri(), &kept);
    (api, rig, kept)
}

fn twenty_one(state: &Latest) -> bool {
    complete(state) && state.reads.len() == 21
}

#[test]
fn older_days_of_hidden_books_only_are_read_past() {
    run(async {
        let (_api, rig, kept) = kept_rig().await;
        read_with_hidden_days(&rig, &kept);
        let screen = rig.home.open_latest_reads();
        let first = until(&screen, complete).await;
        assert_eq!((first.reads.len(), first.more), (20, LatestMore::Older));

        screen.older();

        let all = until(&screen, twenty_one).await;
        assert_eq!(titles(&all).last(), Some(&"Book 30".to_owned()));
    });
}

fn whole(state: &Latest) -> bool {
    complete(state) && state.more == LatestMore::End && state.reads.len() >= 25
}

#[test]
fn a_chapter_that_moved_back_in_time_has_one_entry() {
    run(async {
        let (_api, rig, kept) = kept_rig().await;
        read_books(&rig, 1..=25);
        days_apart(&kept);
        let screen = rig.home.open_latest_reads();
        until(&screen, complete).await;
        // The newest row, already shown, becomes the oldest with no word to the screen.
        execute(
            &kept,
            "UPDATE progress_entries SET read_at = read_at - 86400000 * 100 \
             WHERE CAST(substr(chapter_id, 25) AS INTEGER) = 25",
        );

        screen.older();

        let all = until(&screen, whole).await;
        let mut chapters: Vec<_> = all.reads.iter().map(|read| &read.chapter_id).collect();
        let listed = chapters.len();
        chapters.sort_by_key(|each| each.as_str());
        chapters.dedup();
        assert_eq!((listed, chapters.len()), (25, 25));
    });
}
