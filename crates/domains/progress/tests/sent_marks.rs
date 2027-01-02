//! A read mark the server had and a later list took back (#950, `BOOK-C25`): only the mark that was
//! read before the list was asked for is removed, and only for the user of the scope.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use common::{ADA, BOB, Fixture, book, chapter_ref, progress, scope_at, user};
use gatuno_progress::{ReadMark, UserKey, WriteError};

/// A mark of chapter `number` of book 1, made by `who`.
fn marked(progress: &Fixture, who: &UserKey, number: u32) -> ReadMark {
    let scope = progress.as_user(who);
    let mark = progress.mark_read(&scope, &chapter_ref(1, number));
    mark.expect("marked")
}

fn marks(progress: &Fixture, who: &UserKey) -> Vec<ReadMark> {
    progress.read_marks(who, &book(1)).expect("marks")
}

#[test]
fn the_sent_marks_given_are_removed_and_the_others_stay() {
    let (progress, ada) = (progress(), user(ADA));
    marked(&progress, &ada, 1);
    marked(&progress, &ada, 2);
    progress.sent();
    marked(&progress, &ada, 3);
    let held = marks(&progress, &ada);
    let given = [held[0].clone(), held[2].clone()];
    let dropped = progress.drop_sent_marks(&progress.as_user(&ada), &given);
    assert_eq!(dropped, Ok(()));
    // The third one waits to be sent.
    assert_eq!(marks(&progress, &ada), held[1..]);
}

#[test]
fn a_mark_made_again_since_it_was_read_stays() {
    let (progress, ada) = (progress(), user(ADA));
    marked(&progress, &ada, 1);
    progress.sent();
    let before = marks(&progress, &ada);
    marked(&progress, &ada, 1);
    progress.sent();
    let scope = progress.as_user(&ada);
    assert_eq!(progress.drop_sent_marks(&scope, &before), Ok(()));
    assert_eq!(marks(&progress, &ada).len(), 1);
}

#[test]
fn the_mark_of_another_user_stays_and_an_old_scope_removes_nothing() {
    let (progress, ada, bob) = (progress(), user(ADA), user(BOB));
    marked(&progress, &ada, 1);
    marked(&progress, &bob, 1);
    progress.sent();
    let held = marks(&progress, &ada);
    let bobs = progress.as_user(&bob);
    assert_eq!(progress.drop_sent_marks(&bobs, &held), Ok(()));
    assert_eq!(marks(&progress, &bob), []);
    assert_eq!(marks(&progress, &ada), held);

    progress.set(&scope_at(1, &ada));
    let stale = progress.drop_sent_marks(&scope_at(0, &ada), &held);
    assert_eq!(stale, Err(WriteError::Stale));
    assert_eq!(marks(&progress, &ada), held);
}
