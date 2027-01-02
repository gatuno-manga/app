//! A text chapter keeps its position (#942, `READ-C30`, `READ-C25`) on the real `progress`
//! crate: what is saved for what the screen shows, and where the chapter opens again.

use gatuno_content::ChapterKind;
use gatuno_core::BookId;
use gatuno_progress::{ChapterProgress, Completion, Save, Target, UserKey};
use gatuno_reader::application::{Finished, Screen};
use gatuno_reader::domain::{Body, Loaded, Place, State as Shown, TextBody};
use serde_json::Value;

use super::common::{
    ADA, AKIRA, Rig, chapter, mount, mount_images, rig, rig_signed_in, run, settled, text_chapter,
};

const HTML: &str = include_str!("../text_reader/count/chapter.html");
const MARKDOWN: &str = include_str!("../text_reader/count/chapter.md");
const PLAIN: &str = include_str!("../text_reader/count/chapter.txt");

/// A plain text of `count` paragraphs of 150 words: 10 of them are 1,500 words, 5 pages.
fn blocks(number: u32, count: usize) -> Value {
    let paragraph = vec!["w"; 150].join(" ");
    text_chapter(number, "plain", &vec![paragraph; count].join("\n\n"))
}

const fn place(block: u32, thousandths: u16) -> Place {
    Place { block, thousandths }
}

fn ada() -> UserKey {
    UserKey::User(gatuno_core::UserId::new(ADA).expect("id"))
}

fn row(rig: &Rig, user: &UserKey, number: u32) -> Option<ChapterProgress> {
    rig.progress
        .progress(user, &chapter(number))
        .expect("store")
}

/// The page, the completion and the total of the guest's row.
fn kept(rig: &Rig, number: u32) -> Option<(u32, Completion, Option<u32>)> {
    let row = row(rig, &UserKey::Guest, number);
    row.map(|each| (each.page, each.completion, each.total_pages))
}

fn revision(rig: &Rig, number: u32) -> Option<u64> {
    row(rig, &UserKey::Guest, number).map(|each| each.revision)
}

fn marked(rig: &Rig, user: &UserKey, number: u32) -> Option<u64> {
    let found = rig.progress.read_mark(user, &chapter(number));
    found.expect("store").map(|each| each.revision)
}

/// A row as a pull from the website would leave it.
fn keep(rig: &Rig, number: u32, (page, total): (u32, Option<u32>)) {
    let target = Target {
        book: BookId::new(AKIRA).expect("id"),
        chapter: chapter(number),
        kind: ChapterKind::Text,
        total_pages: total,
    };
    let save = Save {
        target,
        page,
        furthest: page,
    };
    rig.progress
        .save(&rig.progress.scope(), &save)
        .expect("saved");
}

/// The screen of chapter `number` once it loaded.
async fn open(rig: &Rig, number: u32) -> (Screen, Loaded) {
    let screen = rig.reader.open(chapter(number), None);
    let Shown::Loaded(loaded) = settled(&screen).await else {
        panic!("the chapter opens");
    };
    screen.flush().await;
    (screen, loaded)
}

fn text_of(loaded: &Loaded) -> &TextBody {
    let Body::Text(text) = &loaded.body else {
        panic!("a text chapter");
    };
    text
}

/// A screen one block high with its top at `top`.
async fn show(screen: &Screen, top: Place) {
    let bottom = place(top.block.saturating_add(1), top.thousandths);
    screen.text_visible(top, bottom);
    screen.flush().await;
}

#[test]
fn the_loaded_state_of_a_text_chapter_has_its_pages_in_each_format() {
    run(async {
        let rig = rig().await;
        let chapters = [
            ("html", HTML, 2),
            ("markdown", MARKDOWN, 3),
            ("plain", PLAIN, 2),
            ("plain", "", 1),
        ];
        each_opens_with_its_pages(&rig, &chapters).await;
    });
}

async fn each_opens_with_its_pages(rig: &Rig, chapters: &[(&str, &str, u32)]) {
    for (number, each) in (1..).zip(chapters) {
        opens_with_its_pages(rig, number, *each).await;
    }
}

/// Chapter `number` of `content` opens with `pages` pages, and its first one is saved.
async fn opens_with_its_pages(rig: &Rig, number: u32, (format, content, pages): (&str, &str, u32)) {
    mount(rig, number, &text_chapter(number, format, content)).await;
    let (_screen, loaded) = open(rig, number).await;
    let text = text_of(&loaded);
    // The count and the page the bars show, as for an image chapter.
    let positions = loaded.pages.iter().map(|each| each.position);
    assert!(positions.eq(0..pages), "{format} {number}");
    assert_eq!((loaded.start_page, text.start), (0, Place::TOP));
    let first = Some((0, Completion::Reading, Some(pages)));
    assert_eq!(kept(rig, number), first, "the first open saves page 0");
    assert_eq!(marked(rig, &UserKey::Guest, number), None);
}

#[test]
fn a_scroll_saves_the_page_it_stands_for_also_back() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(4, 0)).await;
        assert_eq!(kept(&rig, 2), Some((2, Completion::Reading, Some(5))));
        assert_eq!(screen.current_page(), 2);
        show(&screen, place(2, 0)).await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Reading, Some(5))));
        let before = revision(&rig, 2);
        show(&screen, place(2, 100)).await;
        assert_eq!(revision(&rig, 2), before, "the same page is not written");
        screen.text_visible(place(99, 0), place(99, 0));
        screen.text_visible(place(6, 0), place(5, 0));
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(revision(&rig, 2), before, "no page of a text is taken");
        assert_eq!(screen.current_page(), 1);
    });
}

/// Opens chapter 2, which was kept at page 2, shows where it starts and leaves.
async fn opened_and_closed(rig: &Rig) {
    let (screen, loaded) = open(rig, 2).await;
    let start = text_of(&loaded).start;
    // (2 + 0.1) / 5 of 1,500 words is word 630: block 4, 200 thousandths.
    assert_eq!((loaded.start_page, start), (2, place(4, 200)));
    // A tall screen there: 630 words above of 900 off it is page 3. Then a rotation: the
    // same top, and less below it.
    screen.text_visible(start, place(8, 200));
    screen.flush().await;
    assert_eq!(screen.current_page(), 3, "the page on the screen");
    screen.text_visible(start, place(5, 200));
    screen.flush().await;
    assert_eq!(screen.current_page(), 2);
    screen.close();
}

#[test]
fn the_chapter_reopens_at_its_kept_page_and_the_first_screen_saves_nothing() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (2, None));
        let before = revision(&rig, 2);
        opened_and_closed(&rig).await;
        opened_and_closed(&rig).await;
        opened_and_closed(&rig).await;
        assert_eq!(revision(&rig, 2), before);
        let (screen, loaded) = open(&rig, 2).await;
        show(&screen, text_of(&loaded).start).await;
        show(&screen, place(6, 0)).await;
        assert_eq!(kept(&rig, 2), Some((3, Completion::Reading, Some(5))));
    });
}

#[test]
fn a_finished_text_chapter_opens_at_the_top_and_keeps_its_last_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        let (screen, _) = open(&rig, 2).await;
        assert_eq!(screen.mark_finished().await, Finished::Stored);
        let finished = Some((4, Completion::Completed, Some(5)));
        assert_eq!(kept(&rig, 2), finished);
        assert_eq!(marked(&rig, &UserKey::Guest, 2), Some(1));
        screen.close();
        let (screen, loaded) = open(&rig, 2).await;
        assert_eq!((loaded.start_page, text_of(&loaded).start), (0, Place::TOP));
        show(&screen, Place::TOP).await;
        assert_eq!(kept(&rig, 2), finished);
        show(&screen, place(2, 0)).await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Completed, Some(5))));
    });
}

#[test]
fn a_text_kept_on_its_last_page_reopens_there_until_its_end_was_read() {
    run(async {
        let rig = rig().await;
        // 2 pages: 60% of the read part is the last one.
        mount(&rig, 2, &blocks(2, 4)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(1, 800)).await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Reading, Some(2))));
        screen.close();
        let (screen, loaded) = open(&rig, 2).await;
        let start = text_of(&loaded).start;
        assert_eq!(loaded.start_page, 1);
        show(&screen, start).await;
        screen.text_visible(place(2, 0), place(3, 1000));
        screen.flush().await;
        screen.close();
        let (_screen, loaded) = open(&rig, 2).await;
        assert_eq!(loaded.start_page, 0, "read to its end");
    });
}

#[test]
fn a_website_row_of_a_text_opens_at_its_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (4, None));
        let (_screen, loaded) = open(&rig, 2).await;
        assert_eq!(loaded.start_page, 4, "the last page, with its end not read");
    });
}

#[test]
fn a_kept_page_past_a_text_that_got_shorter_opens_the_last_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (9, Some(20)));
        let before = revision(&rig, 2);
        let (screen, loaded) = open(&rig, 2).await;
        let text = text_of(&loaded);
        assert_eq!(loaded.start_page, 4);
        assert_eq!(text.start, text.position.place_of(4));
        show(&screen, text.start).await;
        assert_eq!(revision(&rig, 2), before, "the clamp is not a save");
    });
}

#[test]
fn a_text_is_read_at_80_percent_and_completed_at_its_end() {
    run(async {
        let rig = rig_signed_in().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(7, 110)).await;
        assert_eq!(marked(&rig, &ada(), 2), None, "79%");
        show(&screen, place(7, 200)).await;
        assert_eq!(marked(&rig, &ada(), 2), Some(1), "80%");
        let at_80 = row(&rig, &ada(), 2).map(|each| (each.page, each.completion));
        assert_eq!(at_80, Some((4, Completion::Reading)), "not its end yet");
        screen.text_visible(place(9, 0), place(9, 1000));
        screen.flush().await;
        let end = row(&rig, &ada(), 2).map(|each| (each.page, each.completion));
        assert_eq!(end, Some((4, Completion::Completed)));
        assert_eq!(marked(&rig, &ada(), 2), Some(1), "once per opened chapter");
    });
}

#[test]
fn the_last_page_of_a_text_is_not_its_end() {
    run(async {
        let rig = rig().await;
        // 2 pages: the second one starts at half of the read part.
        mount(&rig, 2, &blocks(2, 4)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(2, 0)).await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Reading, Some(2))));
        assert_eq!(marked(&rig, &UserKey::Guest, 2), None);
    });
}

#[test]
fn a_chapter_of_one_page_is_not_read_by_opening_it_and_80_percent_needs_no_other_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 2)).await;
        let (screen, _) = open(&rig, 2).await;
        assert_eq!(kept(&rig, 2), Some((0, Completion::Reading, Some(1))));
        screen.text_visible(Place::TOP, place(0, 500));
        screen.flush().await;
        assert_eq!(kept(&rig, 2), Some((0, Completion::Reading, Some(1))));
        assert_eq!(marked(&rig, &UserKey::Guest, 2), None);
        // 240 words above of 300 - 10 off the screen.
        screen.text_visible(place(1, 600), place(1, 650));
        screen.flush().await;
        assert_eq!(marked(&rig, &UserKey::Guest, 2), Some(1));
        assert_eq!(kept(&rig, 2), Some((0, Completion::Reading, Some(1))));
        screen.text_visible(place(1, 500), place(1, 1000));
        screen.flush().await;
        assert_eq!(kept(&rig, 2), Some((0, Completion::Completed, Some(1))));
    });
}

#[test]
fn a_text_that_fits_on_the_screen_is_read_when_it_is_shown() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 4)).await;
        let (screen, _) = open(&rig, 2).await;
        screen.text_visible(Place::TOP, place(3, 1000));
        screen.flush().await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Completed, Some(2))));
        assert_eq!(marked(&rig, &UserKey::Guest, 2), Some(1));
        screen.close();
        let before = revision(&rig, 2);
        let (screen, loaded) = open(&rig, 2).await;
        assert_eq!(loaded.start_page, 0, "finished");
        screen.text_visible(Place::TOP, place(3, 1000));
        screen.flush().await;
        assert_eq!(revision(&rig, 2), before);
    });
}

#[test]
fn a_screen_that_stops_at_the_end_on_the_way_in_marks_nothing() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (3, Some(5)));
        let before = revision(&rig, 2);
        let (screen, _) = open(&rig, 2).await;
        // A screen so high that the place of page 3 cannot be at its top.
        screen.text_visible(place(3, 0), place(9, 1000));
        screen.flush().await;
        assert_eq!(revision(&rig, 2), before);
        assert_eq!(marked(&rig, &UserKey::Guest, 2), None);
        assert_eq!(screen.current_page(), 4, "the page on the screen");
    });
}

#[test]
fn a_text_place_says_nothing_of_an_image_chapter() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 5).await;
        let (screen, _) = open(&rig, 1).await;
        screen.text_visible(Place::TOP, place(0, 1000));
        screen.flush().await;
        assert_eq!(kept(&rig, 1), Some((0, Completion::Reading, Some(5))));
    });
}

#[test]
fn a_screen_that_changes_below_the_same_top_is_no_move() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(4, 0)).await;
        let before = (revision(&rig, 2), kept(&rig, 2));
        // Less, then more on the screen: 80%, and the end of the text.
        screen.text_visible(place(4, 0), place(9, 0));
        screen.text_visible(place(4, 0), place(9, 1000));
        screen.flush().await;
        assert_eq!((revision(&rig, 2), kept(&rig, 2)), before);
        assert_eq!(marked(&rig, &UserKey::Guest, 2), None);
        assert_eq!(screen.current_page(), 4, "the page on the screen");
    });
}

#[test]
fn a_text_that_comes_to_fit_whole_is_read_with_no_scroll() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 4)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        screen.text_visible(Place::TOP, place(3, 1000));
        screen.flush().await;
        assert_eq!(kept(&rig, 2), Some((1, Completion::Completed, Some(2))));
        assert_eq!(marked(&rig, &UserKey::Guest, 2), Some(1));
    });
}

#[test]
fn what_the_first_screen_showed_goes_with_the_next_move() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (2, Some(5)));
        let (screen, _) = open(&rig, 2).await;
        // The first screen has page 3 already; a short scroll stays on it.
        screen.text_visible(place(4, 200), place(8, 200));
        screen.text_visible(place(4, 300), place(8, 300));
        screen.flush().await;
        assert_eq!(kept(&rig, 2), Some((3, Completion::Reading, Some(5))));
        screen.close();
        mount(&rig, 3, &blocks(3, 10)).await;
        keep(&rig, 3, (3, Some(5)));
        let (screen, _) = open(&rig, 3).await;
        // The first screen is at 80% already, and page 4 stays page 4.
        screen.text_visible(place(7, 200), place(9, 900));
        screen.flush().await;
        assert_eq!(marked(&rig, &UserKey::Guest, 3), None);
        screen.text_visible(place(7, 300), place(9, 950));
        screen.flush().await;
        assert_eq!(marked(&rig, &UserKey::Guest, 3), Some(1));
    });
}

#[test]
fn the_pages_on_the_way_to_the_opening_one_are_ignored() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        keep(&rig, 2, (3, Some(5)));
        let before = revision(&rig, 2);
        let (screen, loaded) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        assert_eq!(screen.current_page(), 3);
        show(&screen, text_of(&loaded).start).await;
        assert_eq!(revision(&rig, 2), before);
    });
}

#[test]
fn back_under_80_percent_and_over_it_again_on_one_page_says_nothing_new() {
    run(async {
        let rig = rig().await;
        // 2 pages: 85% and 60% of the read part are both on the second one.
        mount(&rig, 2, &blocks(2, 4)).await;
        let (screen, _) = open(&rig, 2).await;
        show(&screen, Place::TOP).await;
        show(&screen, place(2, 550)).await;
        show(&screen, place(1, 200)).await;
        show(&screen, place(1, 800)).await;
        let before = revision(&rig, 2);
        assert_eq!(kept(&rig, 2), Some((1, Completion::Reading, Some(2))));
        show(&screen, place(2, 550)).await;
        assert_eq!(revision(&rig, 2), before);
    });
}

#[test]
fn a_completed_text_that_is_read_again_counts_as_read_from_the_first_move() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &blocks(2, 10)).await;
        // Completed, and left at page 1: a furthest of the total is the end.
        keep(&rig, 2, (5, Some(5)));
        keep(&rig, 2, (1, Some(5)));
        assert_eq!(marked(&rig, &UserKey::Guest, 2), None);
        let (screen, loaded) = open(&rig, 2).await;
        show(&screen, text_of(&loaded).start).await;
        show(&screen, place(4, 0)).await;
        assert_eq!(marked(&rig, &UserKey::Guest, 2), Some(1));
    });
}
