//! The pull of the sync (#548): `POST /sync` with nothing to send, first with no cursor and then
//! with the one of the answer, and a delete that comes with it.

use gatuno_core::UserId;
use gatuno_progress::{ChapterProgress, HttpSync, Progress, SyncState, UserKey};
use serde_json::json;

use crate::app::{App, BOOK, chapter, run, signed_in};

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
