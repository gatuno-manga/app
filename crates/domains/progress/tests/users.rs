//! Two users and a guest share a store and see only their own rows.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use common::{ADA, BOB, book, chapter, chapter_ref, image, progress, user};
use gatuno_progress::UserKey;

#[test]
fn a_second_user_does_not_see_the_first_users_rows() {
    let progress = progress();
    let (ada, bob) = (user(ADA), user(BOB));
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 5)))
        .unwrap();
    progress
        .mark_read(&progress.as_user(&ada), &chapter_ref(1, 1))
        .unwrap();

    assert_eq!(progress.progress(&bob, &chapter(1)).unwrap(), None);
    assert!(progress.book_progress(&bob, &book(1)).unwrap().is_empty());
    assert!(progress.recent_books(&bob).unwrap().is_empty());
    assert_eq!(progress.read_mark(&bob, &chapter(1)).unwrap(), None);
    assert!(progress.unsynced_progress(&bob).unwrap().is_empty());
    assert!(progress.unsynced_read_marks(&bob).unwrap().is_empty());
}

#[test]
fn the_same_chapter_has_one_row_per_user() {
    let progress = progress();
    let (ada, bob) = (user(ADA), user(BOB));
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 5)))
        .unwrap();
    let theirs = progress
        .save(&progress.as_user(&bob), &image((1, 10, 2)))
        .unwrap();
    assert_eq!((theirs.page, theirs.revision), (2, 1));
    let ours = progress.progress(&ada, &chapter(1)).unwrap().unwrap();
    assert_eq!((ours.page, ours.revision), (5, 1));
}

#[test]
fn the_guest_has_a_key_of_their_own() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&UserKey::Guest), &image((1, 10, 3)))
        .unwrap();
    // Until a pull adopts or drops it, a user with no row of their own reads the guest's.
    let read = progress.progress(&ada, &chapter(1)).unwrap();
    assert_eq!(read.unwrap().page, 3);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 8)))
        .unwrap();
    let guest = progress.progress(&UserKey::Guest, &chapter(1)).unwrap();
    assert_eq!(guest.unwrap().page, 3);
}

#[test]
fn rows_are_kept_when_the_user_is_not_the_current_one_any_more() {
    // Sign-out changes no row: the crate has no hook for it, so the rows are there when the
    // same user signs in again, and the next user reads none of them.
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 5)))
        .unwrap();
    assert!(
        progress
            .progress(&user(BOB), &chapter(1))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        progress.progress(&ada, &chapter(1)).unwrap().unwrap().page,
        5
    );
}

#[test]
fn rows_survive_a_reopen_of_the_store_directory() {
    use std::sync::Arc;

    use gatuno_core::{ServerAddress, UserId};
    use gatuno_progress::Progress;
    use gatuno_session::{Session, TestAuth};
    use gatuno_store::{Database, Migrations};
    use gatuno_testkit::FakeSecretStore;

    let directory = tempfile::tempdir().unwrap();
    let ada = user(ADA);
    let open = || Arc::new(Database::open(directory.path(), &[Progress::set()]).unwrap());
    let origin = ServerAddress::new("https://example.test").unwrap();
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(ADA).unwrap(),
        roles: Vec::new(),
        expires_at: u64::MAX,
    };
    let session = Session::with_auth_state(
        Arc::new(FakeSecretStore::new()),
        origin.origin().clone(),
        &auth,
    );
    let session = Arc::new(session.unwrap());
    let first = Progress::build(open(), Arc::clone(&session));
    first.save(&first.scope(), &image((1, 10, 5))).unwrap();
    let again = Progress::build(open(), session);
    assert_eq!(again.progress(&ada, &chapter(1)).unwrap().unwrap().page, 5);
}
