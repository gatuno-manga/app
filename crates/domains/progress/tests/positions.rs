//! How far a user is in a book (#952): what the server's list says, what waits on this device,
//! and the one value made of both. The content rows are written by the real reads of `content`
//! from answers of api v2.7.0: `books-user` is a signed-in reader's list, `books` a guest's.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod device;

use std::time::Duration;

use gatuno_progress::{BookPosition, Changes, ReachedChapter, Reading, UserKey};
use serde_json::Value;

use device::{ANA, BRUNO, Device, Listed, book, chapter, key, run, server_reading, user_item};

const PORTUGUESE: &str = "pt-BR";
const ENGLISH: &str = "en";

fn place(position: &BookPosition) -> (u32, Option<f64>, Option<u32>) {
    let reached = position.chapter.as_ref().expect("a chapter");
    let number = (1..100).find(|each| chapter(*each) == reached.chapter);
    (number.expect("fixture"), reached.number, reached.total)
}

fn counts(position: &BookPosition) -> (u32, Option<u32>) {
    (position.read, position.chapters)
}

#[test]
fn the_server_alone_says_the_chapter_of_how_many_and_how_many_are_read() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(3, Some((7, 10.5, PORTUGUESE)));
        let item = user_item((1, 40), Some(&[(PORTUGUESE, 20), (ENGLISH, 12)]), &reading);
        device.lists(&[item]).await;
        let found = device.position(1).expect("progress");
        let expected = ReachedChapter {
            chapter: chapter(7),
            number: Some(10.5),
            language: Some(PORTUGUESE.to_owned()),
            total: Some(20),
        };
        assert_eq!(found.chapter, Some(expected));
        assert_eq!(counts(&found), (3, Some(20)));
    });
}

#[test]
fn the_device_alone_says_it_for_a_guest() {
    run(async {
        let device = Device::guest().await;
        device.lists(&[device::guest_item(1, 8)]).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE),
            Listed::new(2, 2.5, PORTUGUESE),
        ];
        device.chapters(1, &chapters).await;
        device.save(1, 2);
        device.mark(1, 1);
        device.mark(1, 2);
        let found = device.position(1).expect("progress");
        assert_eq!(place(&found), (2, Some(2.5), Some(8)));
        assert_eq!(counts(&found), (2, Some(8)));
    });
}

#[test]
fn a_row_that_waits_wins_over_the_server_and_the_server_over_a_sent_one() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(0, Some((1, 1.0, PORTUGUESE)));
        device.lists(&[user_item((1, 9), None, &reading)]).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE),
            Listed::new(3, 3.0, PORTUGUESE),
        ];
        device.chapters(1, &chapters).await;
        device.save(1, 3);
        assert_eq!(place(&device.position(1).expect("progress")).0, 3);
        device.sent();
        assert_eq!(place(&device.position(1).expect("progress")).0, 1);
    });
}

#[test]
fn with_no_chapter_of_the_server_the_newest_sent_row_is_it() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(0, None);
        device.lists(&[user_item((1, 9), None, &reading)]).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE),
            Listed::new(3, 3.0, PORTUGUESE),
        ];
        device.chapters(1, &chapters).await;
        device.save(1, 1);
        device.save(1, 3);
        device.sent();
        assert_eq!(place(&device.position(1).expect("progress")).0, 3);
    });
}

#[test]
fn the_newest_of_the_rows_that_wait_is_it_also_after_a_newer_sent_one() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(0, Some((9, 9.0, PORTUGUESE)));
        device.lists(&[user_item((1, 20), None, &reading)]).await;
        let chapters = [1, 2, 3].map(|each| Listed::new(each, f64::from(each), PORTUGUESE));
        device.chapters(1, &chapters).await;
        device.save(1, 1);
        device.save(1, 2);
        assert_eq!(place(&device.position(1).expect("progress")).0, 2);
        device.save(1, 3);
        device.sent_chapter(3);
        assert_eq!(place(&device.position(1).expect("progress")).0, 2);
    });
}

#[test]
fn the_total_is_of_the_language_of_the_chapter_else_of_the_book() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(1, Some((5, 2.0, ENGLISH)));
        let per_language = [(PORTUGUESE, 4), (ENGLISH, 12)];
        let item = user_item((1, 30), Some(&per_language), &reading);
        device.lists(&[item]).await;
        let found = device.position(1).expect("progress");
        assert_eq!((place(&found).2, found.chapters), (Some(12), Some(12)));

        let chapters = [Listed::new(2, 2.0, PORTUGUESE), Listed::new(3, 3.0, "es")];
        device.chapters(1, &chapters).await;
        device.save(1, 2);
        assert_eq!(place(&device.position(1).expect("progress")).2, Some(4));
        device.save(1, 3);
        assert_eq!(place(&device.position(1).expect("progress")).2, Some(30));
    });
}

#[test]
fn a_number_above_the_total_has_no_total_and_the_number_equal_to_it_has() {
    run(async {
        let device = Device::of(ANA).await;
        let past = server_reading(5, Some((1, 66.0, PORTUGUESE)));
        let last = server_reading(5, Some((2, 40.0, PORTUGUESE)));
        let half = server_reading(5, Some((3, 40.5, PORTUGUESE)));
        let items = [(1, past), (2, last), (3, half)]
            .map(|(number, reading)| user_item((number, 40), None, &reading));
        device.lists(&items).await;
        let total_of = |number| place(&device.position(number).expect("progress")).2;
        assert_eq!(
            (total_of(1), total_of(2), total_of(3)),
            (None, Some(40), None)
        );
        let past = device.position(1).expect("progress");
        assert_eq!(counts(&past), (5, Some(40)));
    });
}

#[test]
fn a_total_of_zero_is_not_known() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(5, Some((1, 2.0, PORTUGUESE)));
        device.lists(&[user_item((1, 0), None, &reading)]).await;
        let found = device.position(1).expect("progress");
        assert_eq!(place(&found), (1, Some(2.0), None));
        assert_eq!(counts(&found), (5, None));
    });
}

#[test]
fn a_chapter_this_device_never_saw_has_no_number_and_no_total() {
    run(async {
        let device = Device::guest().await;
        device.lists(&[device::guest_item(1, 8)]).await;
        device.save(1, 4);
        let found = device.position(1).expect("progress");
        let reached = found.chapter.expect("chapter");
        assert_eq!(reached.chapter, chapter(4));
        assert_eq!(
            (reached.number, reached.language, reached.total),
            (None, None, None)
        );
    });
}

#[test]
fn a_mark_that_waits_counts_once_and_not_when_the_server_has_the_chapter() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(2, Some((1, 1.0, PORTUGUESE)));
        device.lists(&[user_item((1, 20), None, &reading)]).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE).read(),
            // The same number in another language: the server counts it once.
            Listed::new(2, 1.0, ENGLISH),
            Listed::new(3, 3.0, PORTUGUESE),
            // One chapter in two languages.
            Listed::new(4, 4.0, PORTUGUESE),
            Listed::new(5, 4.0, ENGLISH),
        ];
        device.chapters(1, &chapters).await;
        device.mark(1, 1);
        device.mark(1, 2);
        assert_eq!(device.position(1).expect("progress").read, 2);
        device.mark(1, 3);
        device.mark(1, 4);
        device.mark(1, 5);
        assert_eq!(device.position(1).expect("progress").read, 4);
    });
}

#[test]
fn a_sent_mark_is_in_the_count_of_the_server() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(1, None);
        device.lists(&[user_item((1, 20), None, &reading)]).await;
        device.chapters(1, &[Listed::new(3, 3.0, PORTUGUESE)]).await;
        device.mark(1, 3);
        assert_eq!(device.position(1).expect("progress").read, 2);
        device.sent();
        assert_eq!(device.position(1).expect("progress").read, 1);
    });
}

#[test]
fn a_book_with_no_count_of_the_server_counts_what_is_known_here() {
    run(async {
        let device = Device::of(ANA).await;
        device.details(1, 20).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE).read(),
            Listed::new(2, 2.0, PORTUGUESE).read(),
            Listed::new(3, 3.0, PORTUGUESE),
        ];
        device.chapters(1, &chapters).await;
        device.mark(1, 2);
        device.sent();
        device.mark(1, 3);
        let found = device.position(1).expect("progress");
        assert_eq!((found.chapter, found.read), (None, 3));
    });
}

#[test]
fn the_number_read_is_never_above_the_chapters_beside_it() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(9, Some((1, 2.0, ENGLISH)));
        let item = user_item((1, 12), Some(&[(PORTUGUESE, 12), (ENGLISH, 4)]), &reading);
        device.lists(&[item]).await;
        let found = device.position(1).expect("progress");
        assert_eq!(counts(&found), (4, Some(4)));
    });
}

#[test]
fn a_book_with_no_progress_has_no_value() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(0, None);
        let items = [
            user_item((1, 12), None, &reading),
            user_item((2, 12), None, &server_reading(1, None)),
        ];
        device.lists(&items).await;
        let found = device.positions(&[1, 2, 3]);
        assert_eq!(found.keys().collect::<Vec<_>>(), [&book(2)]);
    });
}

#[test]
fn nobody_else_s_rows_marks_or_server_progress_count() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(3, Some((1, 1.0, PORTUGUESE)));
        device.lists(&[user_item((1, 20), None, &reading)]).await;
        device
            .chapters(1, &[Listed::new(2, 2.0, PORTUGUESE).read()])
            .await;
        device.save(1, 2);
        device.mark(1, 2);

        device.sign_in(BRUNO);
        assert_eq!(device.position(1), None);
        let none = server_reading(0, None);
        device.lists(&[user_item((1, 20), None, &none)]).await;
        assert_eq!(device.position(1), None);
        device.sign_out();
        assert_eq!(device.position(1), None);
        let of_ana = device.positions_of(&key(ANA), &[1]);
        assert_eq!(place(&of_ana[&book(1)]), (2, Some(2.0), Some(20)));
        assert_eq!(of_ana[&book(1)].read, 3);

        device.save(1, 6);
        assert_eq!(at_unseen(&device.position(1).expect("progress")), 6);
        // Until a pull adopts it, an account reads the guest's row of a chapter it has none of
        // (#548); the marks and the count of the server stay its own.
        let of_ana = device.positions_of(&key(ANA), &[1]);
        assert_eq!(at_unseen(&of_ana[&book(1)]), 6);
        assert_eq!(of_ana[&book(1)].read, 3);
    });
}

fn at_unseen(position: &BookPosition) -> u32 {
    let reached = position.chapter.as_ref().expect("a chapter");
    (1..100)
        .find(|each| chapter(*each) == reached.chapter)
        .expect("fixture")
}

async fn told(changes: &mut Changes) {
    let woken = tokio::time::timeout(Duration::from_secs(5), changes.changed());
    woken.await.expect("told").expect("alive");
}

#[test]
fn a_save_in_the_reader_changes_the_value_and_wakes_who_shows_it() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(0, Some((1, 1.0, PORTUGUESE)));
        device.lists(&[user_item((1, 9), None, &reading)]).await;
        let chapters = [
            Listed::new(1, 1.0, PORTUGUESE),
            Listed::new(2, 2.0, PORTUGUESE),
        ];
        device.chapters(1, &chapters).await;
        let mut changes = device.progress.changes();
        device.save(1, 2);
        told(&mut changes).await;
        assert_eq!(place(&device.position(1).expect("progress")).0, 2);
        device.mark(1, 2);
        told(&mut changes).await;
        assert_eq!(device.position(1).expect("progress").read, 1);
    });
}

#[test]
fn a_later_list_replaces_the_progress_and_one_without_it_keeps_it() {
    run(async {
        let device = Device::of(ANA).await;
        let first = server_reading(3, Some((1, 4.0, PORTUGUESE)));
        let per_language = [(PORTUGUESE, 10)];
        let item = user_item((1, 30), Some(&per_language), &first);
        device.lists(&[item]).await;
        // A details answer has neither, and a list as a guest gets it no `readingProgress`.
        device.details(1, 30).await;
        device.lists(&[device::guest_item(1, 30)]).await;
        let kept = device.position(1).expect("progress");
        assert_eq!(
            (place(&kept), counts(&kept)),
            ((1, Some(4.0), Some(10)), (3, Some(10)))
        );

        let none = server_reading(1, None);
        device.lists(&[user_item((1, 30), None, &none)]).await;
        let next = device.position(1).expect("progress");
        assert_eq!((next.chapter.clone(), next.read), (None, 1));
    });
}

#[test]
fn a_saved_list_still_says_where_the_user_is() {
    run(async {
        let device = Device::of(ANA).await;
        let reading = server_reading(2, Some((1, 4.0, PORTUGUESE)));
        device.lists(&[user_item((1, 30), None, &reading)]).await;
        let saved = device.saved_list().await;
        let progress = &saved[0].list_progress;
        assert_eq!(
            progress.reading.as_ref().map(|each| each.chapters_read),
            Some(2)
        );
    });
}

/// Book `number`, with that many chapters read and one of them saved last.
fn read_so_far(number: u32) -> Value {
    let reading = server_reading(number, Some((number, 1.0, PORTUGUESE)));
    user_item((number, 40), None, &reading)
}

#[test]
fn twenty_books_are_one_read_of_the_store_with_as_many_statements_as_one_book() {
    run(async {
        let device = Device::of(ANA).await;
        let items: Vec<Value> = (1..=20).map(read_so_far).collect();
        device.lists(&items).await;
        let all: Vec<u32> = (1..=20).collect();
        let (one, statements_of_one) = device.traced(&[1]);
        let (twenty, statements_of_twenty) = device.traced(&all);
        assert_eq!((one.len(), twenty.len()), (1, 20));
        assert_eq!(statements_of_twenty, statements_of_one);
        assert_eq!(twenty[&book(20)].read, 20);
    });
}

#[test]
fn no_book_asked_is_no_answer() {
    run(async {
        let device = Device::guest().await;
        let found = device.positions_of(&UserKey::Guest, &[]);
        assert!(found.is_empty());
    });
}

#[test]
fn before_a_pull_a_card_says_the_chapter_the_book_page_has_last() {
    run(async {
        let device = Device::guest().await;
        device.save(1, 2);
        device.sign_in(ANA);
        let item = user_item((1, 20), None, &server_reading(0, None));
        device.lists(&[item]).await;
        device.chapters(1, &[Listed::new(2, 2.0, PORTUGUESE)]).await;
        let card = device.position(1).and_then(|found| found.reading());
        let expected = Reading::Chapter {
            number: 2.0,
            total: Some(20),
        };
        assert_eq!(card, Some(expected));
        // The book page takes the chapter read last from the rows it lists.
        let page = device.progress.last_read(&key(ANA), &book(1));
        assert_eq!(page.expect("store").expect("a row").chapter, chapter(2));
    });
}
