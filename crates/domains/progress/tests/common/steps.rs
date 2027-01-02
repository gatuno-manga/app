//! What the tests of the push share.

use std::time::Duration;

use gatuno_progress::{Completion, Elsewhere, Opening, SyncError, SyncState};
use gatuno_testkit::time::timeout;
use serde_json::Value;

use super::api::{Api, stamp};
use super::common::{chapter, image};
use super::world::World;

/// A world with the mock api.
pub async fn started() -> (World, Api) {
    let world = World::start().await;
    let api = Api::on(&world.server).await;
    (world, api)
}

/// One run.
///
/// # Errors
/// Those of the run.
pub async fn sync(world: &World) -> Result<(), SyncError> {
    world.progress.begin().sync(&world.sync).await
}

/// One run, which has to succeed.
///
/// # Panics
/// When the run fails.
pub async fn synced(world: &World) {
    sync(world).await.expect("sync");
}

/// The page, whether it waits and the base of a row.
pub type Kept = (u32, SyncState, Option<String>);

/// What Ada keeps of a chapter.
///
/// # Panics
/// When she keeps nothing of it.
#[must_use]
pub fn kept(world: &World, number: u32) -> Kept {
    let row = world.kept(number).expect("a row");
    (row.page, row.sync, row.server_stamp)
}

/// A row that was sent, on the base of write `second`.
#[must_use]
pub fn sent_as(page: u32, second: u32) -> Kept {
    (page, SyncState::Synced, Some(stamp(second)))
}

/// A row that waits on the base of write `second`.
#[must_use]
pub fn waits_on(page: u32, second: u32) -> Kept {
    (page, SyncState::Unsynced, Some(stamp(second)))
}

/// `(pageIndex, baseUpdatedAt)` of every row of every push.
///
/// # Panics
/// When what it expects does not hold.
#[must_use]
pub fn pushed(api: &Api) -> Vec<Vec<(u64, Value)>> {
    let of_row = |row: &Value| {
        (
            row["pageIndex"].as_u64().unwrap(),
            row["baseUpdatedAt"].clone(),
        )
    };
    let pushes = api.pushes();
    pushes
        .iter()
        .map(|rows| rows.iter().map(of_row).collect())
        .collect()
}

/// A save of Ada's made while the next request is on its way.
///
/// # Panics
/// When what it expects does not hold.
pub fn saves_during(world: &World, api: &Api, (number, page): (u32, u32)) {
    let progress = world.progress.clone();
    api.state().during.push_back(Box::new(move |_| {
        let scope = progress.scope();
        progress.save(&scope, &image((number, 10, page))).unwrap();
    }));
}

/// Chapter 1 synced at page 3 on both sides (write 1), then saved at page 4.
pub async fn saved_over_a_synced_row() -> (World, Api) {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    drop(world.save(1, 4));
    api.forget();
    (world, api)
}

/// The reader is told of page `page`.
///
/// # Panics
/// When what it expects does not hold.
pub async fn told(reader: &mut Opening, page: u32) {
    let expected = Elsewhere::Row {
        page,
        total_pages: Some(10),
        completion: Completion::Reading,
    };
    let news = timeout(Duration::from_secs(1), reader.news()).await;
    assert_eq!(news.ok().flatten(), Some(expected));
}

/// A run that is a pull only.
///
/// # Panics
/// When what it expects does not hold.
pub async fn nothing_of_it_is_sent(world: &World, api: &Api) {
    api.forget();
    synced(world).await;
    assert_eq!(api.paths(), ["/sync"]);
}

/// Ada reads chapter 1 from the server's position: synced at page 3, the reader registered and a
/// run that answered for it.
pub async fn reading() -> (World, Api, Opening) {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    let scope = world.progress.scope();
    let opening = world.progress.follow(&scope, &chapter(1));
    synced(&world).await;
    api.forget();
    (world, api, opening)
}
