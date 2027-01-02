//! The object of the page over scripted ports: whose downloads it shows, how often it reads, and
//! what becomes of an action.

use std::sync::Arc;
use std::time::Duration;

use gatuno_downloads::{Request, State as Download};
use gatuno_library::Screen;
use gatuno_library::application::PACE;
use gatuno_library::domain::{Cause, Item, Notice, Page, Sort, State, Unreadable};
use tokio::runtime::Handle;
use tokio::time::Instant;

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
        let screen = open(&shelf);
        assert_eq!(screen.state(), State::Loading);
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
        until(&screen, |page| is_titled(page, "of the guest")).await;
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        assert_eq!(screen.state(), State::Loading);
        shelf.tell(Cause::Surroundings);
        until(&screen, |page| is_titled(page, "of Ada")).await;
    });
}

#[test]
fn an_action_is_of_the_user_the_page_was_shown_to() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        let screen = open(&shelf);
        screen.act_on_all(Request::Delete);
        until(&screen, |page| is_queued(page, 1)).await;
        shelf.hold();
        screen.act_on_book(book(1), Request::Pause);
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        // Nothing is shown for Ada yet, so nothing can be asked.
        assert_eq!(screen.state(), State::Loading);
        screen.act_on_all(Request::Delete);
        shelf.tell(Cause::Surroundings);
        until(&screen, |page| is_titled(page, "of Ada")).await;
        screen.act_on_all(Request::Pause);
        shelf.release();
        let orders = shelf.orders(2).await;
        let wanted = [
            (Request::Pause, Some(book(1)), None),
            (Request::Pause, None, Some(user(ADA))),
        ];
        assert_eq!(orders, wanted);
    });
}

#[test]
fn what_was_not_done_is_told_until_it_is_dismissed_and_never_to_another_user() {
    run(async {
        let shelf = FakeShelf::with(one("A", 1));
        shelf.fail(3);
        let screen = open(&shelf);
        until(&screen, |page| is_queued(page, 1)).await;
        screen.act_on_all(Request::Pause);
        let notice = Some(Notice::Incomplete { chapters: 3 });
        until(&screen, |page| page.notice == notice).await;
        screen.dismiss_notice();
        until(&screen, |page| page.notice.is_none()).await;
        shelf.hold();
        screen.act_on_all(Request::Pause);
        shelf.sign_in(Some(user(ADA)), one("of Ada", 1));
        shelf.tell(Cause::Surroundings);
        until(&screen, |page| is_titled(page, "of Ada")).await;
        shelf.release();
        shelf.orders(2).await;
        screen.act_on_all(Request::Resume);
        shelf.orders(3).await;
        // The notice of the last order is the first Ada is told.
        let told = until(&screen, |page| page.notice.is_some()).await;
        assert!(is_titled(&told, "of Ada"));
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

async fn another_read(shelf: &FakeShelf, before: u32) {
    while shelf.reads() == before {
        tokio::task::yield_now().await;
    }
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
        another_read(&shelf, reads).await;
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
        screen.act_on_all(Request::Delete);
        screen.close();
        let reads = shelf.reads();
        screen.act_on_all(Request::Pause);
        screen.retry();
        shelf.release();
        let orders = shelf.orders(1).await;
        assert_eq!(orders, [(Request::Delete, None, None)]);
        tokio::time::sleep(PACE).await;
        assert_eq!(shelf.reads(), reads);
        assert_eq!(shelf.orders(1).await.len(), 1);
    });
}
