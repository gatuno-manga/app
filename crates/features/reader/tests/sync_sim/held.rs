//! A move made between the run storing the server's row and the reader saying it saw it: it is
//! held, and what the reader does then says what becomes of it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use gatuno_testkit::block_on_paused;
use gatuno_testkit::time::sleep;

use super::model::{Row, chapter_of};
use super::server::locked;
use super::world::World;

async fn a_moment() {
    sleep(Duration::from_millis(5)).await;
}

/// Another device of the account leaves chapter 0 at `page`.
fn elsewhere(world: &World, page: u32) {
    let row = Row {
        page,
        total: Some(10),
        completion: gatuno_progress::Completion::Reading,
        state: gatuno_progress::RowState::Live,
        written: 0,
        writer: 9,
    };
    locked(&world.server).write((1, 0), &row);
}

fn page_of_server(world: &World) -> Option<u32> {
    locked(&world.server).rows.get(&(1, 0)).map(|row| row.page)
}

/// The chapter is open, and the server's position, page 6, is `late` seconds from its reader.
async fn on_the_way(late: u64) -> World {
    let mut world = World::new(1);
    a_moment().await;
    elsewhere(&world, 6);
    let death = &world.devices[0].death;
    death.late.store(late, Ordering::SeqCst);
    world.devices[0].open(0, None);
    a_moment().await;
    assert_eq!(world.devices[0].death.waiting.load(Ordering::SeqCst), 1);
    world
}

async fn turn(world: &World, page: u32) {
    let open = world.devices[0].open.as_ref().expect("open");
    open.screen.page_visible(page);
    open.screen.flush().await;
}

fn shown(world: &World) -> u32 {
    world.devices[0]
        .open
        .as_ref()
        .expect("open")
        .screen
        .current_page()
}

fn kept(world: &World) -> Option<u32> {
    let row = world.devices[0].own(1, chapter_of(0).as_str());
    row.map(|(page, _, _)| page)
}

#[test]
fn a_reader_that_stays_saves_where_it_is_once_it_has_seen() {
    block_on_paused(async {
        let world = on_the_way(3).await;
        turn(&world, 1).await;
        turn(&world, 2).await;
        // Held: the server's row stands until the reader has seen it.
        assert_eq!((kept(&world), page_of_server(&world)), (Some(6), Some(6)));
        // No move after it: the reader stops reading here.
        sleep(Duration::from_secs(60)).await;
        assert_eq!((shown(&world), kept(&world)), (2, Some(2)));
        assert_eq!(page_of_server(&world), Some(2));
    })
    .unwrap();
}

#[test]
fn a_reader_that_stays_after_the_window_still_saves_the_move_it_made_in_that_moment() {
    block_on_paused(async {
        let world = on_the_way(8).await;
        sleep(Duration::from_secs(6)).await;
        turn(&world, 1).await;
        sleep(Duration::from_secs(60)).await;
        assert_eq!((shown(&world), page_of_server(&world)), (1, Some(1)));
    })
    .unwrap();
}

#[test]
fn a_reader_that_jumps_saves_nothing_and_writes_over_nothing() {
    block_on_paused(async {
        let world = on_the_way(3).await;
        sleep(Duration::from_secs(60)).await;
        assert_eq!((shown(&world), kept(&world)), (6, Some(6)));
        assert_eq!(page_of_server(&world), Some(6));
        assert_eq!(
            locked(&world.server).clock,
            1,
            "nothing was written over it"
        );
    })
    .unwrap();
}
