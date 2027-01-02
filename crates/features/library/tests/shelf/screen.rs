//! The object of the page over scripted ports: whose downloads it shows, how often it reads, and
//! what becomes of an action.

use std::sync::Arc;
use std::time::Duration;

use gatuno_downloads::{Request, State as Download};
use gatuno_library::Screen;
use gatuno_library::application::PACE;
use gatuno_library::domain::{Cause, Item, Notice, Page, Sort, State, Unreadable, Viewer};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::time::{Instant, timeout};

use super::fakes::{ADA, FakeShelf, book, item, run, until, user};

fn one(title: &str, chapters: u32) -> Vec<Item> {
    vec![item((1, title), &[(Download::QUEUED, chapters)], 10)]
}

fn open(shelf: &Arc<FakeShelf>) -> Screen {
    Screen::open(shelf.ports(), &Handle::current(), Sort::Largest)
}

fn is_titled(page: &Page, title: &str) -> bool {
    let first = page.books.first();
    first.is_some_and(|row| row.title.as_deref() == Some(title))
}

fn is_queued(page: &Page, chapters: u32) -> bool {
    page.now.is_some_and(|now| now.chapters == chapters)
}

#[test]
fn it_opens_loading_and_follows_the_records() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.hold_reads();
        let screen = open(&shelf);
        assert_eq!(screen.state(), State::Loading);
        shelf.release_reads();
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.set(Ok(one("A", 2)));
        shelf.tell(Cause::Records);
        until(&screen, |page| is_queued(page, 2)).await;
    });
}

#[test]
fn a_user_who_leaves_takes_the_page_away_before_anything_is_read_or_told() {
    run(async {
        let shelf = FakeShelf::with(one("of the guest", 1));
        let screen = open(&shelf);
        let guest = until(&screen, |page| is_titled(page, "of the guest")).await;
        shelf.hold_reads();
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        assert_eq!(screen.state(), State::Loading);
        shelf.release_reads();
        shelf.tell(Cause::Surroundings);
        let ada = until(&screen, |page| is_titled(page, "of Ada")).await;
        // What tells a reader that it is another user's page, when it never saw the one between.
        assert_ne!(guest.viewer, ada.viewer);
    });
}

#[test]
fn a_page_of_the_same_user_has_the_same_viewer_in_another_process() {
    let of_user = |text| Viewer::of(Some(&user(text)));
    assert_eq!(of_user(ADA), of_user(ADA));
    assert_ne!(of_user(ADA), Viewer::of(None));
    let printed = format!("{:?}", of_user(ADA));
    assert!(!printed.contains(ADA), "{printed}");
}

/// Whether the page showed anything of a read that began before `happens`, if only for a moment.
async fn shows_a_stale_read(
    shelf: &Arc<FakeShelf>,
    happens: impl FnOnce(&FakeShelf) + Send,
) -> bool {
    shelf.hold_reads();
    let screen = open(shelf);
    let shown = screen.watch();
    shelf.another_read(0).await;
    happens(shelf);
    shelf.tell(Cause::Surroundings);
    shelf.hold_next_read();
    // The next read starts after the page took the answer of this one.
    shelf.another_read(1).await;
    // Not `state()`, which looks at the user by itself, nor the value, which the page may have taken
    // away again.
    let has_shown = shown.has_changed().expect("open");
    shelf.release_reads();
    has_shown
}

#[test]
fn what_was_read_for_a_user_who_left_meanwhile_is_not_shown() {
    run(async {
        let shelf = FakeShelf::with(one("of the guest", 1));
        let signs_in = |shelf: &FakeShelf| shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        assert!(!shows_a_stale_read(&shelf, signs_in).await);
    });
}

#[test]
fn what_was_read_in_a_session_that_ended_is_not_shown_to_the_same_user_either() {
    run(async {
        let shelf = FakeShelf::with(one("before", 1));
        let again = |shelf: &FakeShelf| shelf.sign_in(None, one("after", 1));
        assert!(!shows_a_stale_read(&shelf, again).await);
    });
}

#[test]
fn a_user_who_leaves_after_the_last_look_of_a_read_is_not_shown_it() {
    run(async {
        let shelf = FakeShelf::with(one("of the guest", 1));
        shelf.sign_in_as_a_read_ends(user(ADA));
        assert!(!shows_a_stale_read(&shelf, |_| ()).await);
    });
}

#[test]
fn an_action_is_of_the_user_the_page_was_shown_to() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.hold_reads();
        let screen = open(&shelf);
        // Nothing is shown yet, so nothing can be asked.
        screen.act_on_all(Request::Delete);
        shelf.release_reads();
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.hold();
        screen.act_on_book(book(1), Request::Pause);
        shelf.hold_reads();
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        // Nor for Ada.
        assert_eq!(screen.state(), State::Loading);
        screen.act_on_all(Request::Delete);
        shelf.release_reads();
        shelf.tell(Cause::Surroundings);
        until(&screen, |page| is_titled(page, "of Ada")).await;
        screen.act_on_all(Request::Resume);
        shelf.release();
        let wanted = [
            (Request::Pause, Some(book(1)), None),
            (Request::Resume, None, Some(user(ADA))),
        ];
        assert_eq!(shelf.orders(2).await, wanted);
    });
}

const NOT_DONE: Option<Notice> = Some(Notice::Incomplete { chapters: 3 });

#[test]
fn what_was_not_done_is_told_until_it_is_dismissed() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.fail_once(3);
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        screen.act_on_all(Request::Pause);
        until(&screen, |page| page.notice == NOT_DONE).await;
        screen.dismiss_notice();
        until(&screen, |page| page.notice.is_none()).await;
    });
}

#[test]
fn a_notice_goes_with_the_user_it_was_told_to() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.fail_once(3);
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        screen.act_on_all(Request::Pause);
        until(&screen, |page| page.notice == NOT_DONE).await;
        let mut states = screen.watch();
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        shelf.tell(Cause::Surroundings);
        assert_eq!(next_of(&mut states, "of Ada").await.notice, None);
    });
}

/// Waits for a page with this title and asks the screen nothing, since that looks at the user.
async fn next_of(states: &mut watch::Receiver<State>, title: &str) -> Page {
    let wanted = |state: &State| matches!(state, State::Loaded(page) if is_titled(page, title));
    let found = timeout(Duration::from_secs(10), states.wait_for(wanted)).await;
    let state = found.expect("in time").expect("open").clone();
    match state {
        State::Loaded(page) => *page,
        State::Loading | State::Failed => panic!("not a page"),
    }
}

#[test]
fn a_notice_goes_also_when_the_next_user_comes_with_nothing_shown_in_between() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.fail_once(3);
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        screen.act_on_all(Request::Pause);
        until(&screen, |page| page.notice == NOT_DONE).await;
        let mut states = screen.watch();
        shelf.sign_in_as_a_read_begins(user(ADA), one("of Ada", 1));
        shelf.tell(Cause::Surroundings);
        assert_eq!(next_of(&mut states, "of Ada").await.notice, None);
    });
}

#[test]
fn a_closed_page_leaves_no_task_behind() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        drop(screen);
        let over = timeout(Duration::from_secs(10), until_alone(&shelf));
        over.await.expect("no task holds the downloads");
    });
}

async fn until_alone(shelf: &Arc<FakeShelf>) {
    while Arc::strong_count(shelf) > 1 {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

#[test]
fn what_was_not_done_for_a_user_who_left_is_not_told_to_the_next() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.fail_once(3);
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.hold();
        screen.act_on_all(Request::Pause);
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        shelf.tell(Cause::Surroundings);
        until(&screen, |page| is_titled(page, "of Ada")).await;
        screen.act_on_all(Request::Resume);
        shelf.release();
        // The second begins after the end of the first was told.
        shelf.orders(2).await;
        shelf.set(Ok(one("of Ada", 7)));
        shelf.tell(Cause::Surroundings);
        let page = until(&screen, |page| is_queued(page, 7)).await;
        assert_eq!(page.notice, None);
    });
}

async fn files_end(shelf: &FakeShelf) {
    for _ in 0..200 {
        shelf.tell(Cause::Records);
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

#[test]
fn files_that_end_many_times_a_second_are_read_at_the_pace_of_the_page() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        let start = Instant::now();
        let before = shelf.reads();
        files_end(&shelf).await;
        shelf.set(Ok(one("A", 9)));
        shelf.tell(Cause::Records);
        until(&screen, |page| is_queued(page, 9)).await;
        let paces = start.elapsed().as_millis().div_euclid(PACE.as_millis());
        let reads = u128::from(shelf.reads().saturating_sub(before));
        let most = paces.saturating_add(2);
        assert!(reads <= most, "{reads} reads in {paces} paces");
    });
}

#[test]
fn a_command_does_not_wait_for_the_pace() {
    run(async {
        let items = vec![
            item((1, "B"), &[(Download::Done, 1)], 9),
            item((2, "A"), &[(Download::Done, 1)], 1),
        ];
        let screen = open(&FakeShelf::with(items));
        until(&screen, |page| is_titled(page, "B")).await;
        screen.set_sort(Sort::Title);
        until(&screen, |page| is_titled(page, "A")).await;
    });
}

#[test]
fn a_read_that_fails_keeps_the_page_and_a_first_one_says_so_until_it_works() {
    run(async {
        let shelf = FakeShelf::with(Vec::new());
        shelf.set(Err(Unreadable));
        let screen = open(&shelf);
        let mut states = screen.watch();
        let failed = states.wait_for(|state| *state == State::Failed).await;
        drop(failed.expect("open"));
        shelf.set(Ok(one("A", 1)));
        screen.retry();
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.set(Err(Unreadable));
        let reads = shelf.reads();
        screen.retry();
        shelf.another_read(reads).await;
        // The next one starts after the page took the answer of this one.
        screen.retry();
        shelf.another_read(reads.saturating_add(1)).await;
        assert!(matches!(screen.state(), State::Loaded(_)));
    });
}

#[test]
fn a_page_that_is_closed_reads_no_more_and_what_was_asked_is_carried_out() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.hold();
        shelf.hold_reads();
        let before = shelf.reads();
        screen.act_on_all(Request::Delete);
        // The action wakes one read, which is on its thread when the page closes.
        shelf.another_read(before).await;
        shelf.set(Ok(one("A", 5)));
        screen.close();
        screen.act_on_all(Request::Pause);
        screen.retry();
        shelf.release_reads();
        shelf.unwatched().await;
        assert_eq!(shelf.reads(), before.saturating_add(1));
        shelf.release();
        assert_eq!(shelf.orders(1).await, [(Request::Delete, None, None)]);
    });
}
