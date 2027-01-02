//! What the page says of the records.

use gatuno_downloads::{ByteCount, Failure, Progress, Queued, Request, State, Waiting};
use gatuno_library::domain::{
    Attention, Item, Link, Now, Offers, Others, Page, Phase, Portion, Removal, Room, Seen,
    Standing, Viewer,
};

use super::fakes::item;

const BY_NETWORK: State = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));
const BY_SERVER: State = State::Queued(Queued::Waiting(Waiting::Connection));
const RUNNING: State = State::Running(Progress::EMPTY);

fn seen(free: Option<u64>) -> Seen {
    Seen {
        viewer: Viewer::default(),
        free: free.map(ByteCount::new),
        notice: None,
    }
}

fn shown(items: &[Item]) -> Page {
    Page::of(items, seen(Some(2_000_000_000)))
}

fn standing(parts: &[(State, u32)]) -> Standing {
    let page = shown(&[item((1, "A"), parts, 1)]);
    page.books.first().expect("a row").standing
}

#[test]
fn the_sizes_and_the_counts_of_the_rows_add_up_to_the_totals() {
    let page = shown(&[
        item((1, "A"), &[(State::Done, 7), (State::Paused, 1)], 500),
        item((2, "B"), &[(State::Failed(Failure::Server), 2)], 30),
        item((3, "C"), &[(State::QUEUED, 4)], 0),
    ]);
    let sizes = page.books.iter().map(|row| row.size.get());
    assert_eq!(sizes.sum::<u64>(), page.space.used.get());
    let removal = Removal {
        books: 3,
        chapters: 14,
        size: ByteCount::new(530),
    };
    assert_eq!(page.removal, removal);
}

#[test]
fn a_row_says_the_one_thing_that_matters_most() {
    let failed = State::Failed(Failure::Server);
    let all = [
        (RUNNING, 1),
        (State::QUEUED, 2),
        (BY_NETWORK, 3),
        (failed, 4),
        (State::Paused, 5),
        (State::Done, 6),
    ];
    let without = |count| standing(all.get(count..).expect("some"));
    assert_eq!(without(0), Standing::Downloading { chapters: 1 });
    assert_eq!(without(1), Standing::Queued { chapters: 2 });
    let held = Standing::WaitingForUnmeteredNetwork { chapters: 3 };
    assert_eq!(without(2), held);
    assert_eq!(without(3), Standing::Failed { chapters: 4 });
    assert_eq!(without(4), Standing::Paused { chapters: 5 });
    assert_eq!(without(5), Standing::Settled);
    let both = standing(&[(BY_NETWORK, 3), (BY_SERVER, 1)]);
    assert_eq!(both, Standing::WaitingForConnection { chapters: 4 });
}

#[test]
fn an_action_is_offered_for_the_chapters_it_fits() {
    let failed = State::Failed(Failure::Server);
    let parts = [
        (RUNNING, 1),
        (BY_SERVER, 2),
        (State::Paused, 3),
        (failed, 4),
    ];
    let page = shown(&[item((1, "A"), &parts, 1)]);
    let offers = Offers {
        pause: 3,
        resume: 3,
        retry: 4,
    };
    assert_eq!(page.books.first().expect("a row").offers, offers);
}

#[test]
fn offline_what_is_ready_waits_for_the_connection() {
    let parts = [(State::QUEUED, 2), (BY_NETWORK, 1)];
    let offline = item((1, "A"), &parts, 1).seen(Link::Offline);
    let page = shown(&[offline]);
    let now = page.now.expect("now");
    assert_eq!((now.phase, now.chapters), (Phase::WaitingForConnection, 3));
    let held = item((1, "A"), &[(BY_NETWORK, 1)], 1).seen(Link::Offline);
    let phase = shown(&[held]).now.map(|now| now.phase);
    assert_eq!(phase, Some(Phase::WaitingForUnmeteredNetwork));
}

#[test]
fn what_runs_is_counted_over_every_book() {
    let running = State::Running(Progress::new(48, 80));
    let page = shown(&[
        item((1, "A"), &[(running, 3), (State::QUEUED, 1)], 1),
        item((2, "B"), &[(BY_NETWORK, 10)], 1),
        item((3, "C"), &[(State::Paused, 5)], 1),
    ]);
    let now = Now {
        phase: Phase::Downloading,
        chapters: 3,
        behind: 11,
        books: 2,
        finished: 48,
        planned: 80,
        action: Request::Pause,
    };
    assert_eq!(page.now, Some(now));
}

#[test]
fn paused_chapters_are_said_when_nothing_is_active_also_beside_failed_ones() {
    let failed = State::Failed(Failure::Server);
    let page = shown(&[
        item((1, "A"), &[(State::Paused, 3), (failed, 1)], 1),
        item((2, "B"), &[(State::Paused, 5)], 1),
    ]);
    let now = page.now.expect("now");
    assert_eq!((now.phase, now.chapters, now.books), (Phase::Paused, 8, 2));
    assert_eq!(now.action, Request::Resume);
    let settled = shown(&[item((1, "A"), &[(State::Done, 3), (failed, 1)], 1)]);
    assert_eq!(settled.now, None);
}

fn attention(items: &[Item]) -> Option<Attention> {
    shown(items).attention
}

#[test]
fn a_failure_names_its_book_and_reason_when_there_is_one() {
    let timed_out = |number, title| {
        let parts = [(State::Failed(Failure::TimedOut), 2)];
        item((number, title), &parts, 1)
    };
    let one = attention(&[
        timed_out(1, "Hikari"),
        item((2, "B"), &[(State::Done, 1)], 1),
    ]);
    let wanted = Attention {
        chapters: 2,
        books: 1,
        title: Some("Hikari".to_owned()),
        reason: Some(Failure::TimedOut),
    };
    assert_eq!(one, Some(wanted));
    let two = attention(&[timed_out(1, "Hikari"), timed_out(2, "B")]).expect("failed");
    assert_eq!((two.books, two.title), (2, None));
    assert_eq!(two.reason, Some(Failure::TimedOut));
    let other = item((3, "C"), &[(State::Failed(Failure::Server), 1)], 1);
    let mixed = attention(&[timed_out(1, "Hikari"), other]).expect("failed");
    assert_eq!(mixed.reason, None);
    assert_eq!(attention(&[item((1, "A"), &[(State::Done, 1)], 1)]), None);
}

#[test]
fn the_bar_names_the_three_largest_and_adds_up_the_rest() {
    let done = [(State::Done, 1)];
    let sized = |number, size| item((number, "A"), &done, size);
    let items = [5, 40, 0, 30, 20, 1].into_iter().zip(1..);
    let items: Vec<Item> = items.map(|(size, number)| sized(number, size)).collect();
    let space = shown(&items).space;
    let named: Vec<u64> = space.largest.iter().map(|each| each.size.get()).collect();
    assert_eq!(named, [40, 30, 20]);
    let others = Others {
        books: 2,
        size: ByteCount::new(6),
    };
    assert_eq!(space.others, Some(others), "a book with no file is no part");
    let few = shown(&[sized(1, 9)]).space;
    let named = Portion {
        title: Some("A".to_owned()),
        size: ByteCount::new(9),
    };
    assert_eq!((few.largest, few.others), (vec![named], None));
}

#[test]
fn less_than_a_gigabyte_is_little_and_an_unknown_space_is_not() {
    let room = |free: Option<u64>| Page::of(&[], seen(free)).space.room;
    assert_eq!(room(Some(999_999_999)), Room::Low);
    assert_eq!(room(Some(1_000_000_000)), Room::Enough);
    assert_eq!(room(None), Room::Enough);
}

#[test]
fn a_book_with_no_cached_row_still_shows_with_its_actions() {
    let known = item((1, "A"), &[(State::Done, 3), (State::Paused, 1)], 70);
    let page = shown(&[Item {
        face: None,
        ..known
    }]);
    let row = page.books.first().expect("a row");
    assert_eq!((&row.title, row.total, row.done), (&None, None, 3));
    assert_eq!((row.size.get(), row.offers.resume), (70, 1));
}

#[test]
fn a_count_of_the_server_that_is_old_is_never_below_what_is_held() {
    let page = shown(&[item((1, "A"), &[(State::Done, 12)], 1)]);
    assert_eq!(page.books.first().expect("a row").total, Some(12));
}
