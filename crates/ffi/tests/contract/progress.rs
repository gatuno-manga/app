//! The sync. The pull (#548): `POST /sync` with nothing to send, first with no cursor and then
//! with the one of the answer, and a delete that comes with it. The push (#487), with two stores
//! of one account as two devices: accepted, a conflict with and without a base, the app's own
//! save after a lost answer, a deleted row, a chapter the api does not have, and the read marks.

use std::sync::Arc;

use gatuno_content::{ChapterKind, Content};
use gatuno_core::{ChapterId, ErrorCode, UserId};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, ChapterRef, Completion, HttpSync, MarkOutcome, Progress,
    PullAnswer, PushAnswer, Save, Scope, SyncError, SyncFuture, SyncServer, SyncState, Target,
    UserKey,
};
use gatuno_store::Migrations;
use gatuno_testkit::in_memory_store;
use serde_json::json;

use crate::app::{App, BOOK, book, chapter, run, signed_in};

/// A chapter no other test saves a position in.
const CHAPTER: u32 = 4;

async fn pulled(app: &App, progress: &Progress) -> Option<ChapterProgress> {
    let operation = progress.begin();
    let server = HttpSync::new(std::sync::Arc::clone(&app.http));
    operation.pull(&server).await.expect("POST /sync");
    let state = app.session.auth_state().current();
    let user: UserId = state.user_id().expect("signed in").clone();
    let kept = progress.progress(&UserKey::User(user), &chapter(CHAPTER));
    kept.expect("store")
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_pull_brings_a_saved_position_and_then_its_delete() {
    run(async {
        let app = signed_in().await;
        let place = json!({"chapterId": chapter(CHAPTER).as_str(), "bookId": BOOK,
            "pageIndex": 3, "totalPages": 9, "completed": false});
        let request = app.http.post("/users/me/reading-progress");
        let request = request.header("content-type", "application/json");
        request.body(place.to_string()).send().await.expect("saved");
        let progress = Progress::build(app.database.clone(), app.session.clone());
        let row = pulled(app, &progress).await.expect("the row");
        assert_eq!((row.page, row.total_pages), (3, Some(9)));
        assert_eq!(row.sync, SyncState::Synced);
        assert!(row.server_stamp.is_some());
        // Again with the cursor of the first answer, which the api reads as a date.
        assert_eq!(pulled(app, &progress).await, Some(row));
        let route = format!(
            "/users/me/reading-progress/chapter/{}",
            chapter(CHAPTER).as_str()
        );
        app.http.delete(&route).send().await.expect("deleted");
        assert_eq!(pulled(app, &progress).await, None);
    });
}

/// A device of the account: a store of its own.
fn another_device(app: &App) -> Progress {
    let sets = [Content::set(), Progress::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    Progress::build(database, Arc::clone(&app.session))
}

fn server(app: &App) -> HttpSync {
    HttpSync::new(Arc::clone(&app.http))
}

async fn synced(app: &App, device: &Progress) {
    let run = device.begin().sync(&server(app)).await;
    run.expect("POST /users/me/reading-progress/sync");
}

/// Saves `page` of ten of chapter `number`.
fn save(device: &Progress, number: ChapterId, page: u32) {
    let target = Target {
        book: book(BOOK),
        chapter: number,
        kind: ChapterKind::Image,
        total_pages: Some(10),
    };
    let save = Save {
        target,
        page,
        furthest: page,
    };
    device.save(&device.scope(), &save).expect("save");
}

fn signed(app: &App) -> UserKey {
    let state = app.session.auth_state().current();
    UserKey::User(state.user_id().expect("signed in").clone())
}

/// The page and whether it waits, of a chapter on a device.
fn kept(app: &App, device: &Progress, number: &ChapterId) -> Option<(u32, SyncState)> {
    let row = device.progress(&signed(app), number).expect("store");
    row.map(|row| (row.page, row.sync))
}

/// The push reaches the api and its answer is lost on the way back.
#[derive(Debug)]
struct Lost(HttpSync);

async fn lose(
    server: &HttpSync,
    scope: &Scope,
    pushed: (Option<&str>, &[ChapterProgress]),
) -> Result<PushAnswer, SyncError> {
    server.push(scope, pushed).await?;
    Err(SyncError::Request(ErrorCode::Transient))
}

impl SyncServer for Lost {
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        self.0.pull(scope, since)
    }

    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        pushed: (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(lose(&self.0, scope, pushed))
    }

    fn mark_batch<'call>(
        &'call self,
        scope: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        self.0.mark_batch(scope, chapters)
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        self.0.mark_one(scope, chapter)
    }
}

/// Two devices on one chapter: the first writes it, the second conflicts with no base and then
/// writes on the base it got, and the first conflicts with its old one.
async fn two_devices_conflict(app: &App, (one, other): (&Progress, &Progress)) {
    let read = chapter(3);
    save(one, read.clone(), 1);
    synced(app, one).await;
    assert_eq!(kept(app, one, &read), Some((1, SyncState::Synced)));
    save(other, read.clone(), 0);
    synced(app, other).await;
    assert_eq!(kept(app, other, &read), Some((1, SyncState::Synced)));
    save(other, read.clone(), 5);
    synced(app, other).await;
    save(one, read.clone(), 2);
    synced(app, one).await;
    assert_eq!(kept(app, one, &read), Some((5, SyncState::Synced)));
}

/// The second device finishes the chapter, and the first, reading it, moves back: its push is
/// sent again over the new stamp and takes back no end.
async fn an_end_is_not_taken_back(app: &App, (one, other): (&Progress, &Progress)) {
    let read = chapter(5);
    save(one, read.clone(), 1);
    synced(app, one).await;
    let _reader = one.follow(&one.scope(), &read);
    synced(app, one).await;
    synced(app, other).await;
    save(other, read.clone(), 9);
    synced(app, other).await;
    save(one, read.clone(), 7);
    synced(app, one).await;
    let row = one.progress(&signed(app), &read).expect("store");
    let row = row.map(|row| (row.page, row.completion, row.sync));
    assert_eq!(row, Some((7, Completion::Completed, SyncState::Synced)));
}

/// A push whose answer is lost, then a newer save: the conflict is with the app's own row.
async fn own_save(app: &App, device: &Progress) {
    let read = chapter(3);
    save(device, read.clone(), 6);
    let lost = device.begin().sync(&Lost(server(app))).await;
    assert_eq!(lost, Err(SyncError::Request(ErrorCode::Transient)));
    save(device, read.clone(), 7);
    synced(app, device).await;
    assert_eq!(kept(app, device, &read), Some((7, SyncState::Unsynced)));
    synced(app, device).await;
    assert_eq!(kept(app, device, &read), Some((7, SyncState::Synced)));
}

async fn deleted_row(app: &App, device: &Progress) {
    let read = chapter(3);
    let route = format!("/users/me/reading-progress/chapter/{}", read.as_str());
    app.http.delete(&route).send().await.expect("deleted");
    save(device, read.clone(), 8);
    synced(app, device).await;
    assert_eq!(kept(app, device, &read), None);
    save(device, read.clone(), 0);
    synced(app, device).await;
    assert_eq!(kept(app, device, &read), Some((0, SyncState::Synced)));
}

/// More rows than one request takes, of chapters the api does not have: each is rejected and
/// dropped.
async fn unknown_chapters(app: &App, device: &Progress) {
    for number in 1000..1501 {
        save(device, chapter(number), 1);
    }
    synced(app, device).await;
    let waiting = device.unsynced_progress(&signed(app)).expect("store");
    assert_eq!(waiting, []);
}

/// The marks: api up to v2.7.0 answers 404 to the batch, so each goes alone.
async fn read_marks(app: &App, device: &Progress) {
    for number in [chapter(3), chapter(999)] {
        let mark = ChapterRef {
            book: book(BOOK),
            chapter: number,
        };
        device.mark_read(&device.scope(), &mark).expect("mark");
    }
    synced(app, device).await;
    let waiting = device.unsynced_read_marks(&signed(app)).expect("store");
    let waiting: Vec<ChapterId> = waiting.into_iter().map(|mark| mark.chapter).collect();
    assert_eq!(waiting, [chapter(999)]);
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_push_is_settled_row_by_row_and_the_marks_follow() {
    run(async {
        let app = signed_in().await;
        let (one, other) = (another_device(app), another_device(app));
        two_devices_conflict(app, (&one, &other)).await;
        an_end_is_not_taken_back(app, (&one, &other)).await;
        own_save(app, &one).await;
        deleted_row(app, &one).await;
        unknown_chapters(app, &one).await;
        read_marks(app, &one).await;
    });
}
