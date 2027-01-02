//! The task that keeps the state true: it follows the user of the session and the profile of
//! `account`, and refreshes the profile once for each user the screen is open for.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use gatuno_account::ProfileState;
use gatuno_core::UserId;

use crate::application::shared::{Shared, next_of};
use crate::domain::{Reach, Refreshed, Watcher};

/// When a refresh that was refused for too many requests is tried again: past the window of a
/// minute of the api.
const LIMITED_RETRY: Duration = Duration::from_secs(60);

/// What the task watches. Made before it runs, so no change is missed.
pub(super) struct Watches {
    users: Watcher<Option<UserId>>,
    profiles: Watcher<ProfileState>,
}

impl Watches {
    pub(super) fn of(shared: &Shared) -> Self {
        Self {
            users: shared.ports.users.watch(),
            profiles: shared.ports.profiles.watch(),
        }
    }
}

/// Runs until the screen closes.
pub(super) async fn follow(shared: Arc<Shared>, watches: Watches) {
    let users = follow_users(&shared, watches.users);
    let profiles = follow_profiles(&shared, watches.profiles);
    tokio::join!(users, profiles);
}

async fn follow_profiles(shared: &Shared, mut profiles: Watcher<ProfileState>) {
    loop {
        next_of(&mut profiles).await;
        shared.publish();
    }
}

/// A change of the session stops the refresh that runs and starts one for who is there now.
async fn follow_users(shared: &Shared, mut users: Watcher<Option<UserId>>) {
    let mut user = users.current();
    loop {
        user = tokio::select! {
            biased;
            next = next_of(&mut users) => next,
            never = refresh_for(shared, user) => match never {},
        };
        shared.update(|work| work.settle(user.as_ref()));
    }
}

/// Refreshes, again when a server that could not be reached answers, and then waits for the
/// caller to stop it.
async fn refresh_for(shared: &Shared, user: Option<UserId>) -> Infallible {
    if let Some(user) = user {
        refresh_until_settled(shared, &user).await;
    }
    std::future::pending().await
}

async fn refresh_until_settled(shared: &Shared, user: &UserId) {
    // Made before the first request, whose own failure is what marks the server unreachable.
    let mut reach = shared.ports.server.watch();
    // Once, so that a server that keeps refusing is not asked for ever.
    let mut retries = 1_u8;
    let mut refreshed = refresh_once(shared, user).await;
    while let Some(wait) = retry_of(refreshed, &mut retries) {
        match wait {
            Wait::Reconnection => reachable_again(&mut reach).await,
            Wait::Limit => tokio::time::sleep(LIMITED_RETRY).await,
        }
        refreshed = refresh_once(shared, user).await;
    }
}

/// What the next try waits for.
enum Wait {
    Reconnection,
    /// [`LIMITED_RETRY`].
    Limit,
}

/// What to wait for before the next try; `None` when there is none.
fn retry_of(refreshed: Refreshed, retries: &mut u8) -> Option<Wait> {
    match refreshed {
        Refreshed::Offline => Some(Wait::Reconnection),
        Refreshed::Limited => {
            let left = retries.checked_sub(1)?;
            *retries = left;
            Some(Wait::Limit)
        }
        Refreshed::Settled => None,
    }
}

async fn refresh_once(shared: &Shared, user: &UserId) -> Refreshed {
    let refreshed = refresh(shared).await;
    shared.update(|work| work.refreshed(user.clone()));
    refreshed
}

/// One refresh. An upload that ends meanwhile stops it: the answer of the upload is newer, and
/// this one could bring the old image back.
async fn refresh(shared: &Shared) -> Refreshed {
    tokio::select! {
        biased;
        () = shared.uploaded.notified() => Refreshed::Settled,
        refreshed = shared.ports.profiles.refresh() => refreshed,
    }
}

async fn reachable_again(reach: &mut Watcher<Reach>) {
    while next_of(reach).await != Reach::Reachable {}
}
