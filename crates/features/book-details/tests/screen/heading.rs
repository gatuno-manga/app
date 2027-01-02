//! The number in the button and "N of M read" on an open screen (`BOOK-C22`, `BOOK-C23`): they
//! follow what is saved and marked, and are those of the user of the session.

use gatuno_book_details::domain::{Details, Primary, ReadCount};

use super::common::{akira, chapter, details_where, loaded, rig, run, same, save};

fn header(details: &Details) -> (Option<f64>, Option<(u32, u32)>) {
    let read = details.read.map(|ReadCount { read, total }| (read, total));
    (details.primary_number, read)
}

fn says(number: Option<f64>, read: (u32, u32)) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| header(details) == (number, Some(read))
}

#[test]
fn a_book_not_started_says_none_of_its_chapters_is_read() {
    run(async {
        let rig = rig().await;
        let details = loaded(&rig.details.open(akira())).await;
        same(header(&details), (None, Some((0, 3))));
    });
}

#[test]
fn a_save_and_a_read_mark_move_the_header_of_an_open_screen() {
    run(async {
        let rig = rig().await;
        let screen = rig.details.open(akira());
        loaded(&screen).await;
        save(&rig, 2, (4, 10));
        details_where(&screen, says(Some(2.0), (0, 3))).await;
        rig.mark(1);
        details_where(&screen, says(Some(2.0), (1, 3))).await;
    });
}

#[test]
fn after_a_finished_chapter_the_number_is_the_one_of_the_next() {
    run(async {
        let rig = rig().await;
        save(&rig, 1, (9, 10));
        let screen = rig.details.open(akira());
        details_where(&screen, |each| each.primary_number == Some(2.0)).await;
    });
}

#[test]
fn a_chapter_this_device_never_saw_has_no_number() {
    run(async {
        let rig = rig().await;
        save(&rig, 9, (4, 10));
        let details = loaded(&rig.details.open(akira())).await;
        let resumed = Primary::Continue {
            chapter: chapter(9),
            page: 4,
        };
        same(details.primary, resumed);
        same(details.primary_number, None);
    });
}

#[test]
fn a_book_whose_chapters_are_all_marked_offers_nothing() {
    run(async {
        let rig = rig().await;
        let screen = rig.details.open(akira());
        loaded(&screen).await;
        save(&rig, 2, (4, 10));
        (1..=3).for_each(|number| rig.mark(number));
        let details = details_where(&screen, says(None, (3, 3))).await;
        same(details.primary, Primary::Finished);
    });
}
