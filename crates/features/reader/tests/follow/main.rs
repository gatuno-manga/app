//! Opening at the position another device saved last (`READ-C31`, #943): the real reader over
//! the real `progress`, its triggers and its run, with `HttpMock` as the api. The model of the
//! api and the parts of the rig are the ones of the progress and session tests.

#![cfg(test)]
#![expect(
    clippy::excessive_nesting,
    reason = "a scenario reads top to bottom: a failure fails the test"
)]

#[path = "../../../../domains/progress/tests/common/api.rs"]
pub mod api;
#[path = "../session/common.rs"]
pub mod rig;

/// The ids the model of the api uses.
pub mod common {
    use gatuno_core::BookId;

    pub use super::rig::chapter;

    /// The one book of the rig.
    ///
    /// # Panics
    /// Never: the id is a constant.
    #[must_use]
    pub fn book(_: u32) -> BookId {
        BookId::new(super::rig::AKIRA).expect("id")
    }
}

use std::sync::Arc;
use std::time::Duration;

use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::Reachability;
use gatuno_progress::{
    AppSignals, Completion, HttpSync, SyncServer, SyncSignals, Syncing, UserKey,
};
use gatuno_reader::application::Screen;
use gatuno_reader::domain::{Body, Loaded, Place, State};
use gatuno_testkit::recorded_with;
use gatuno_testkit::time::{sleep, timeout};
use gatuno_testkit::{FakeBiometricPrompt, block_on};
use serde_json::json;
use tokio::runtime::Handle;

use api::Api;
use common::chapter;
use rig::{ADA, Rig, mount, mount_images, rig, rig_signed_in, settled};

/// A signed-in app of Ada whose triggers run, over the model of the api.
struct App {
    rig: Rig,
    api: Api,
    syncing: Syncing,
    /// The triggers watch it, so it lives as long as they do.
    device: Arc<Device>,
}

fn device() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    Arc::new(Device::build(Arc::new(FakeBiometricPrompt::new()), start))
}

fn triggers(rig: &Rig, device: &Device) -> Syncing {
    let signals = AppSignals::new(&rig.session, &rig.http, device);
    let server = Arc::new(HttpSync::new(Arc::clone(&rig.http)));
    let server: Arc<dyn SyncServer> = server;
    let signals: Box<dyn SyncSignals> = Box::new(signals);
    let ports = (server, signals);
    rig.progress.start_sync(&Handle::current(), ports)
}

/// Waits until `done`.
async fn until(what: &str, done: impl Fn() -> bool + Send + Sync) {
    let waiting = async {
        while !done() {
            sleep(Duration::from_millis(5)).await;
        }
    };
    let waited = timeout(Duration::from_secs(10), waiting).await;
    assert!(waited.is_ok(), "waited in vain for {what}");
}

/// Long enough for a run and what follows it on this machine.
async fn a_moment() {
    sleep(Duration::from_millis(700)).await;
}

impl App {
    /// The app with chapter 1 of ten pages, after the run of its start.
    async fn start() -> Self {
        Self::over(rig_signed_in().await).await
    }

    async fn over(rig: Rig) -> Self {
        let api = Api::on(&rig.api).await;
        mount_images(&rig, 1, 10).await;
        let device = device();
        let syncing = triggers(&rig, &device);
        let app = Self {
            rig,
            api,
            syncing,
            device,
        };
        app.requests(1).await;
        a_moment().await;
        app.api.forget();
        app
    }

    async fn requests(&self, count: usize) {
        let what = format!("{count} requests");
        until(&what, || self.api.paths().len() >= count).await;
    }

    /// The next answer comes after `millis`.
    fn slow(&self, millis: u64) {
        self.api.state().delays.push_back(millis);
    }

    fn open(&self, page: Option<u32>) -> Screen {
        self.rig.reader.open(chapter(1), page)
    }

    /// The page this device keeps of chapter 1.
    fn kept(&self) -> Option<u32> {
        let user = UserKey::User(gatuno_core::UserId::new(ADA).expect("id"));
        let row = self
            .rig
            .progress
            .progress(&user, &chapter(1))
            .expect("store");
        row.map(|row| row.page)
    }

    /// This device keeps page `page` of chapter 1, on the base of write 1 of the server.
    async fn synced_at(&self, page: u64) {
        self.api.state().write(1, page);
        let operation = self.rig.progress.begin();
        let server = HttpSync::new(Arc::clone(&self.rig.http));
        operation.pull(&server).await.expect("pull");
        self.api.forget();
    }

    /// The screen of chapter 1 opened at no page, loaded.
    async fn opened(&self) -> Screen {
        let screen = self.open(None);
        settled(&screen).await;
        screen
    }
}

fn loaded(screen: &Screen) -> Loaded {
    match screen.state() {
        State::Loaded(loaded) => loaded,
        other => panic!("not loaded: {other:?}"),
    }
}

/// Waits until the screen is told to show `page`.
async fn moved_to(screen: &Screen, page: u32) {
    let mut states = screen.watch();
    let told = states
        .wait_for(|state| matches!(state, State::Loaded(loaded) if loaded.start_page == page));
    let waited = timeout(Duration::from_secs(10), told).await.is_ok();
    drop(states);
    assert!(
        waited,
        "never moved to page {page}: {:?}",
        loaded(screen).start_page
    );
    assert_eq!(screen.current_page(), page);
}

fn run(test: impl Future<Output = ()>) {
    block_on(test).unwrap();
}

#[test]
fn a_newer_row_that_arrives_before_the_first_move_moves_the_chapter() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        app.slow(500);
        let screen = app.opened().await;
        // The chapter opens from the local row with no wait.
        assert_eq!((loaded(&screen).start_page, screen.current_page()), (0, 0));
        moved_to(&screen, 6).await;
        assert_eq!(app.kept(), Some(6));
        assert_eq!(
            app.api.page(1),
            Some(6),
            "the opening row wrote nothing over it"
        );
        // The place it was moved to is no move of the reader, and a move from it is saved.
        screen.page_visible(6);
        screen.page_visible(2);
        screen.close();
        until("the move to be sent", || app.api.page(1) == Some(2)).await;
    });
}

#[test]
fn a_newer_row_that_arrives_after_the_reader_moved_moves_nothing() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        app.slow(800);
        let screen = app.opened().await;
        screen.page_visible(0);
        screen.page_visible(2);
        app.requests(1).await;
        sleep(Duration::from_millis(1500)).await;
        assert_eq!((loaded(&screen).start_page, screen.current_page()), (0, 2));
    });
}

#[test]
fn a_scroll_inside_a_page_is_a_move_too() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        app.slow(800);
        let screen = app.opened().await;
        screen.scrolled();
        app.requests(1).await;
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(loaded(&screen).start_page, 0);
    });
}

#[test]
fn a_newer_row_that_arrives_after_five_seconds_moves_nothing() {
    run(async {
        let app = App::start().await;
        let screen = app.opened().await;
        app.requests(1).await;
        // The client waits 3 s for an answer, so a position this late comes with a later run.
        sleep(Duration::from_millis(5_300)).await;
        app.api.state().write(1, 6);
        app.rig.progress.opened();
        until("the answer", || app.kept() == Some(6)).await;
        a_moment().await;
        assert_eq!((loaded(&screen).start_page, screen.current_page()), (0, 0));
    });
}

#[test]
fn a_newer_row_within_the_five_seconds_still_moves_the_chapter() {
    run(async {
        let app = App::start().await;
        let screen = app.opened().await;
        app.requests(1).await;
        sleep(Duration::from_millis(4_000)).await;
        app.api.state().write(1, 6);
        app.rig.progress.opened();
        moved_to(&screen, 6).await;
    });
}

#[test]
fn an_unsent_save_of_an_earlier_reading_gives_way_and_the_chapter_moves() {
    run(async {
        let app = App::start().await;
        app.synced_at(3).await;
        let scope = app.rig.progress.scope();
        let earlier = earlier_save(4);
        app.rig.progress.save(&scope, &earlier).expect("save");
        app.api.state().write(1, 8);
        app.slow(500);
        let screen = app.opened().await;
        assert_eq!(loaded(&screen).start_page, 4);
        moved_to(&screen, 8).await;
        assert_eq!((app.api.page(1), app.kept()), (Some(8), Some(8)));
    });
}

fn earlier_save(page: u32) -> gatuno_progress::Save {
    gatuno_progress::Save {
        target: gatuno_progress::Target {
            book: common::book(1),
            chapter: chapter(1),
            kind: gatuno_content::ChapterKind::Image,
            total_pages: Some(10),
        },
        page,
        furthest: page,
    }
}

#[test]
fn a_finished_row_moves_the_chapter_to_the_top() {
    run(async {
        let app = App::start().await;
        app.synced_at(3).await;
        app.api.state().write(1, 9);
        app.api
            .state()
            .rewrite(1, |row| row.completion = Completion::Completed);
        app.slow(500);
        let screen = app.opened().await;
        assert_eq!(loaded(&screen).start_page, 3);
        moved_to(&screen, 0).await;
        // Opening it at the top does not overwrite the last page.
        screen.page_visible(0);
        screen.close();
        a_moment().await;
        assert_eq!((app.api.page(1), app.kept()), (Some(9), Some(9)));
    });
}

#[test]
fn a_chapter_restored_at_a_given_page_stays_there_and_its_next_move_is_sent() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        let screen = app.open(Some(2));
        settled(&screen).await;
        until("the answer", || app.kept() == Some(6)).await;
        a_moment().await;
        assert_eq!((loaded(&screen).start_page, screen.current_page()), (2, 2));
        screen.page_visible(2);
        screen.page_visible(3);
        screen.close();
        until("the move to be sent", || app.api.page(1) == Some(3)).await;
    });
}

#[test]
fn a_server_that_answered_before_the_first_move_lets_the_reader_win_a_conflict() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        let screen = app.opened().await;
        moved_to(&screen, 6).await;
        a_moment().await;
        app.api.state().write(1, 1);
        screen.page_visible(7);
        screen.leave();
        until("the reader's page", || app.api.page(1) == Some(7)).await;
    });
}

#[test]
fn a_reader_that_moved_before_the_answer_does_not_write_over_a_newer_row() {
    run(async {
        let app = App::start().await;
        app.synced_at(3).await;
        app.slow(1_000);
        let screen = app.opened().await;
        // The run of the opening is on its way, with nothing to send.
        app.requests(1).await;
        screen.page_visible(4);
        a_moment().await;
        a_moment().await;
        // Another device writes again before this one sends its move.
        app.api.state().write(1, 8);
        screen.leave();
        until("the row of the server", || app.kept() == Some(8)).await;
        assert_eq!(app.api.page(1), Some(8));
        assert_eq!(screen.current_page(), 4);
    });
}

#[test]
fn leaving_and_closing_send_at_once_and_nothing_moves_a_chapter_that_was_left() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        app.slow(800);
        let screen = app.opened().await;
        screen.leave();
        app.requests(1).await;
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(loaded(&screen).start_page, 0);
        app.api.forget();
        // The pause of a save is 10 s: both are sent long before.
        screen.page_visible(1);
        screen.page_visible(5);
        screen.leave();
        until("the send of leaving", || app.api.page(1) == Some(5)).await;
        screen.page_visible(7);
        screen.close();
        until("the send of the close", || app.api.page(1) == Some(7)).await;
    });
}

#[test]
fn a_guest_is_asked_nothing() {
    run(async {
        let rig = rig().await;
        let api = Api::on(&rig.api).await;
        mount_images(&rig, 1, 10).await;
        let device = device();
        let _syncing = triggers(&rig, &device);
        api.state().write(1, 6);
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(0);
        screen.page_visible(3);
        screen.close();
        a_moment().await;
        assert!(api.paths().is_empty(), "{:?}", api.paths());
    });
}

#[test]
fn offline_nothing_is_asked_and_nothing_moves() {
    run(async {
        let app = App::start().await;
        app.synced_at(3).await;
        let scope = app.rig.progress.scope();
        app.rig
            .progress
            .save(&scope, &earlier_save(4))
            .expect("save");
        app.rig.http.set_reachability(Reachability::Unreachable);
        app.api.forget();
        let screen = app.open(None);
        settled(&screen).await;
        screen.close();
        a_moment().await;
        assert!(app.api.paths().is_empty(), "{:?}", app.api.paths());
    });
}

#[test]
fn a_document_chapter_asks_nothing() {
    run(async {
        let app = App::start().await;
        let document = recorded_with(
            "chapter-pdf",
            &json!({"id": chapter(2).as_str(), "bookId": rig::AKIRA, "title": "D",
                "index": "2.00000", "languageCode": "pt-BR", "contentType": "document",
                "documentPath": "https://cdn.example/v.epub", "documentFormat": "epub",
                "scrapingStatus": "ready"}),
        )
        .expect("recorded");
        mount(&app.rig, 2, &document).await;
        let screen = app.rig.reader.open(chapter(2), None);
        settled(&screen).await;
        a_moment().await;
        assert!(app.api.paths().is_empty(), "{:?}", app.api.paths());
    });
}

#[test]
fn a_sign_out_during_the_run_moves_and_stores_nothing() {
    run(async {
        let app = App::start().await;
        app.api.state().write(1, 6);
        app.slow(800);
        let screen = app.opened().await;
        app.requests(1).await;
        let scope = app.rig.progress.scope();
        drop(app.rig.session.detach());
        app.rig.progress.cancel(&scope);
        sleep(Duration::from_millis(1500)).await;
        assert_eq!(loaded(&screen).start_page, 0);
        assert_ne!(app.kept(), Some(6));
    });
}

/// A text of ten paragraphs of 100 words: four pages of 300.
fn long_text(number: u32) -> serde_json::Value {
    let paragraph = "word ".repeat(100);
    let content = format!("{paragraph}\n\n").repeat(10);
    recorded_with(
        "chapter-text",
        &json!({"id": chapter(number).as_str(), "bookId": rig::AKIRA, "title": "T",
            "index": "1.00000", "languageCode": "pt-BR", "contentType": "text",
            "content": content, "contentFormat": "markdown", "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

fn place(screen: &Screen) -> Place {
    match loaded(screen).body {
        Body::Text(text) => text.start,
        other => panic!("not a text: {other:?}"),
    }
}

#[test]
fn a_text_chapter_moves_to_the_place_of_the_page() {
    run(async {
        let app = App::start().await;
        mount(&app.rig, 2, &long_text(2)).await;
        app.api.state().write(2, 2);
        app.api.state().rewrite(2, |row| row.total = 4);
        app.slow(500);
        let screen = app.rig.reader.open(chapter(2), None);
        settled(&screen).await;
        assert_eq!(place(&screen), Place::TOP);
        moved_to(&screen, 2).await;
        let there = place(&screen);
        assert!(there > Place::TOP, "{there:?}");
        // The screen reports where it was put, which is no move; a scroll after it is one.
        screen.text_visible(there, there);
        let higher = Place {
            block: 0,
            thousandths: 500,
        };
        screen.text_visible(higher, higher);
        screen.leave();
        until("the scroll to be sent", || app.api.page(2) == Some(0)).await;
    });
}

#[test]
fn dropping_the_triggers_leaves_the_reader_as_it_was() {
    run(async {
        let App {
            rig,
            api,
            syncing,
            device: _device,
        } = App::start().await;
        drop(syncing);
        api.state().write(1, 6);
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        a_moment().await;
        assert!(api.paths().is_empty());
        assert_eq!(loaded(&screen).start_page, 0);
    });
}
