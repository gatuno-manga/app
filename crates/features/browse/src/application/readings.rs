//! What the cards say of the reading: asked of `progress` for all the listed books at once, after
//! a page is published and after every save.
//!
//! It is the only writer of [`State::readings`](crate::domain::State::readings) besides the
//! restart that empties the list, and it reads one at a time, so an older answer never replaces a
//! newer one.

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Reading, UserKey};

use super::screen::{Shared, never_ends, when_open};
use crate::domain::{State, Watcher};

/// Follows until the screen ends it. `saved` is made before the first load, so no save is missed.
pub(super) async fn follow(shared: Arc<Shared>, mut saved: Watcher<()>) {
    loop {
        tokio::select! {
            () = shared.listed.notified() => {}
            () = never_ends(&mut saved) => {}
        }
        show(&shared).await;
    }
}

async fn show(shared: &Shared) {
    let positions = &shared.ports.positions;
    let user = positions.user();
    let books = listed(&shared.state.borrow());
    if books.is_empty() {
        return;
    }
    if let Some(found) = positions.readings(&user, books).await {
        when_open(shared, |_| put(shared, &user, found));
    }
}

fn listed(state: &State) -> Vec<BookId> {
    let books = state.books.iter();
    books.map(|book| book.book_id.clone()).collect()
}

/// Puts the answer in the state, unless the user is not `user` any more.
fn put(shared: &Shared, user: &UserKey, found: HashMap<BookId, Reading>) {
    shared
        .state
        .send_if_modified(|state| shared.ports.positions.user() == *user && replaced(state, found));
}

/// Puts `found` in the state. Answers whether a card says something else now.
fn replaced(state: &mut State, found: HashMap<BookId, Reading>) -> bool {
    let differs = state.readings != found;
    state.readings = found;
    differs
}
