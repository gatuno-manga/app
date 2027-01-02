//! What the cards say of the reading: asked of `progress` for the books of all the sections at
//! once, after one is published and after every save.
//!
//! It is the only writer of [`State::readings`], one read at a time, so an older answer never
//! replaces a newer one.

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Reading, UserKey};
use tokio::sync::Notify;

use crate::application::groups::Shared;
use crate::application::screen::{Ports, never_ends};
use crate::domain::{Accounts, Positions, State, Watcher};

pub(super) struct Follower {
    shown: Shown,
    /// Made before the first load, so no save is missed.
    saved: Watcher<()>,
}

/// What a read of the readings takes.
struct Shown {
    positions: Arc<dyn Positions>,
    accounts: Arc<dyn Accounts>,
    state: Shared,
    /// Told when a section was published.
    listed: Arc<Notify>,
}

impl Follower {
    pub(super) fn new(ports: &Ports, state: &Shared, listed: &Arc<Notify>) -> Self {
        let shown = Shown {
            positions: Arc::clone(&ports.positions),
            accounts: Arc::clone(&ports.accounts),
            state: Arc::clone(state),
            listed: Arc::clone(listed),
        };
        Self {
            shown,
            saved: ports.positions.watch(),
        }
    }

    /// Follows until the task is aborted.
    pub(super) async fn follow(self) {
        follow(self.shown, self.saved).await;
    }
}

async fn follow(shown: Shown, mut saved: Watcher<()>) {
    loop {
        due(&shown.listed, &mut saved).await;
        show(&shown).await;
    }
}

/// Waits for a publication or a save.
async fn due(listed: &Notify, saved: &mut Watcher<()>) {
    tokio::select! {
        () = listed.notified() => {}
        () = never_ends(saved) => {}
    }
}

async fn show(shown: &Shown) {
    let user = shown.accounts.current();
    let books: Vec<BookId> = shown.state.read(State::book_ids);
    if books.is_empty() {
        return;
    }
    if let Some(found) = shown.positions.readings(&user, books).await {
        put(shown, &user, found);
    }
}

/// Puts the answer in the state, unless the user is not `user` any more.
fn put(shown: &Shown, user: &UserKey, found: HashMap<BookId, Reading>) {
    shown
        .state
        .change(|state| shown.accounts.current() == *user && replaced(state, found));
}

/// Puts `found` in the state. Answers whether a card says something else now.
fn replaced(state: &mut State, found: HashMap<BookId, Reading>) -> bool {
    let differs = state.readings != found;
    state.readings = found;
    differs
}
