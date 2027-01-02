//! What becomes of a selection when the list is loaded again, and when the host gives it back
//! after its process ended (#580).

use std::time::Duration;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::Details;
use gatuno_content::Order;
use gatuno_core::UserId;

use super::common::{akira, chapter, details_where, loaded, rig, rig_signed_in, run, same};

/// Details with `count` chapters picked.
fn picking(count: u32) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.shelf.selected.map(|all| all.chapters) == Some(count)
}

/// The three chapters of the book, which come in two pages.
async fn whole(screen: &Screen) {
    loaded(screen).await;
    screen.load_more();
    details_where(screen, |details| details.chapters.len() == 3).await;
}

#[test]
fn a_selection_ends_when_the_list_loads_again_without_its_chapters() {
    run(gone_run(&[3], None));
}

#[test]
fn a_selection_keeps_the_chapters_that_are_still_listed() {
    run(gone_run(&[1, 3], Some(1)));
}

/// Picks `picked` of the chapters 1 to 3, and loads the list again when the server has only 1
/// and 2. `left` chapters stay picked; none is the end of the selection.
async fn gone_run(picked: &[u32], left: Option<u32>) {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    whole(&screen).await;
    screen.start_selection(None);
    for &each in picked {
        screen.toggle_selected(&chapter(each));
    }
    // A page that is not the whole list says nothing of the chapters it does not have.
    screen.set_order(Order::Desc);
    details_where(&screen, |details| {
        details.order == Order::Desc && details.chapters.len() == 2
    })
    .await;
    rig.lists_only(&[1, 2], Duration::ZERO).await;
    screen.set_order(Order::Asc);
    let after = details_where(&screen, |details| {
        details.order == Order::Asc && details.chapters.len() == 2
    })
    .await;
    same(after.shelf.selected.map(|all| all.chapters), left);
}

#[test]
fn a_restored_selection_picks_the_chapters_also_those_of_a_later_page() {
    run(restore_run());
}

async fn restore_run() {
    let rig = rig_signed_in().await;
    let first = rig.details.open(akira());
    loaded(&first).await;
    let owner = first.selection_owner();
    assert!(owner.is_some());
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.restore_selection(owner.as_ref(), vec![chapter(1), chapter(3)]);
    details_where(&screen, picking(1)).await;
    screen.load_more();
    details_where(&screen, picking(2)).await;
}

#[test]
fn a_selection_of_another_user_is_not_restored() {
    run(other_user_run());
}

async fn other_user_run() {
    let rig = rig_signed_in().await;
    let screen = rig.details.open(akira());
    whole(&screen).await;
    let other = UserId::new("7f000000-0000-4000-8000-0000000000ff").expect("a user id");
    screen.restore_selection(Some(&other), vec![chapter(1)]);
    screen.restore_selection(None, vec![chapter(2)]);
    // The state after a pick of this screen holds all that was picked before it.
    screen.start_selection(Some(chapter(3)));
    details_where(&screen, picking(1)).await;
    let _detached = rig.session.detach();
    let guest = rig.details.open(akira());
    whole(&guest).await;
    same(guest.selection_owner(), None);
    guest.restore_selection(screen.selection_owner().as_ref(), vec![chapter(1)]);
    guest.start_selection(Some(chapter(3)));
    details_where(&guest, picking(1)).await;
}
