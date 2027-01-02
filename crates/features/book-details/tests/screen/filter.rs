//! The groups of a number in several languages and the one language listed (#1044).

use std::time::{Duration, Instant};

use gatuno_book_details::domain::Cause;
use gatuno_book_details::domain::{
    ChapterRow, Details, Group, GroupPick, LanguageOption, Primary, ReadCount, Tongues, grouped,
};
use gatuno_content::{Order, Origin, ServerRead};
use gatuno_downloads::{Request, Selection, Setting, State};

use super::common::{akira, chapter, idle, same};
use super::desk::these;
use super::fakes::{Reply, Stage, followed, go_on, play, processing, text};

const ENGLISH: &str = "en";
const PORTUGUESE: &str = "pt-BR";

/// Chapters 1 and 2 in English and Portuguese, and chapter 3 in Portuguese alone: numbers 11 and
/// 12 are the two of chapter 1, and so on.
fn book() -> Stage {
    let stage = Stage::new(
        Origin::Server,
        &[
            text(11, 1.0, ENGLISH),
            text(12, 1.0, PORTUGUESE),
            text(21, 2.0, ENGLISH),
            text(22, 2.0, PORTUGUESE),
            text(32, 3.0, PORTUGUESE),
        ],
    );
    stage.counts(&[(ENGLISH, 2), (PORTUGUESE, 3)]);
    stage
}

fn rows_of(details: &Details) -> Vec<gatuno_core::ChapterId> {
    details
        .chapters
        .iter()
        .map(|row| row.chapter_id.clone())
        .collect()
}

fn chapters(numbers: &[u32]) -> Vec<gatuno_core::ChapterId> {
    numbers.iter().map(|&number| chapter(number)).collect()
}

fn head(pick: GroupPick) -> Group {
    Group::Head {
        languages: vec![ENGLISH.to_owned(), PORTUGUESE.to_owned()],
        pick,
    }
}

fn groups(details: &Details) -> Vec<Group> {
    details
        .chapters
        .iter()
        .map(|row| row.group.clone())
        .collect()
}

#[test]
fn a_number_in_several_languages_is_a_group_and_in_one_a_plain_row() {
    play(async {
        let stage = book();
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        let head = || head(GroupPick::Unpicked);
        same(
            groups(&details),
            vec![head(), Group::Member, head(), Group::Member, Group::Single],
        );
    });
}

#[test]
fn a_group_goes_on_across_two_pages() {
    play(async {
        let stage = Stage::new(Origin::Server, &[text(11, 1.0, ENGLISH)]);
        stage.later(&[vec![text(12, 1.0, PORTUGUESE), text(22, 2.0, PORTUGUESE)]]);
        stage.available(&[ENGLISH, PORTUGUESE]);
        let screen = stage.open();
        let first = stage.settle(&screen).await;
        same(groups(&first), vec![Group::Single]);
        screen.load_more();
        let whole = stage.settle(&screen).await;
        same(
            groups(&whole),
            vec![head(GroupPick::Unpicked), Group::Member, Group::Single],
        );
    });
}

#[test]
fn the_filter_is_offered_for_several_languages_alone_the_most_chapters_first() {
    play(async {
        let stage = book();
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        let option = |code: &str, many| LanguageOption {
            code: code.to_owned(),
            chapters: Some(many),
        };
        same(
            details.languages,
            vec![option(PORTUGUESE, 3), option(ENGLISH, 2)],
        );
        same(details.language, None);
        let one = Stage::new(Origin::Server, &[text(11, 1.0, ENGLISH)]);
        let screen = one.open();
        same(one.settle(&screen).await.languages, Vec::new());
    });
}

#[test]
fn a_chosen_language_is_listed_alone_and_kept_and_listed_again_by_the_next_screen() {
    play(async {
        let stage = book();
        let screen = stage.open();
        stage.settle(&screen).await;
        stage.languages_asked();
        screen.set_language(Some(ENGLISH.to_owned()));
        let filtered = stage.settle(&screen).await;
        same(rows_of(&filtered), chapters(&[11, 21]));
        same(groups(&filtered), vec![Group::Single, Group::Single]);
        same(filtered.language.as_deref(), Some(ENGLISH));
        same(filtered.languages.len(), 2);
        assert!(
            stage
                .languages_asked()
                .iter()
                .all(|each| each.as_deref() == Some(ENGLISH))
        );
        same(stage.kept(), vec![Some(ENGLISH.to_owned())]);

        screen.set_language(None);
        same(stage.settle(&screen).await.chapters.len(), 5);
        same(stage.kept(), vec![None]);
    });
}

#[test]
fn the_choice_of_the_device_is_used_from_the_first_page() {
    play(async {
        let stage = book();
        stage.choose(ENGLISH);
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        same(rows_of(&details), chapters(&[11, 21]));
        same(stage.languages_asked(), vec![Some(ENGLISH.to_owned())]);
    });
}

#[test]
fn a_language_the_server_no_longer_has_is_dropped() {
    play(async {
        let stage = book();
        stage.choose("es");
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        same(details.language, None);
        same(details.chapters.len(), 5);
        same(stage.kept(), vec![None]);
    });
}

#[test]
fn the_box_of_a_group_picks_all_of_it_and_then_none() {
    play(async {
        let stage = book();
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.start_selection(Some(chapter(12)));
        let mixed = stage.settle(&screen).await;
        same(
            mixed.chapters.first().map(|row| row.group.clone()),
            Some(head(GroupPick::Mixed)),
        );
        screen.toggle_group(&chapter(11));
        let all = stage.settle(&screen).await;
        same(
            all.chapters.first().map(|row| row.group.clone()),
            Some(head(GroupPick::Picked)),
        );
        same(all.shelf.selected.map(|picked| picked.chapters), Some(2));
        // From any row of the group.
        screen.toggle_group(&chapter(12));
        let none = stage.settle(&screen).await;
        same(
            none.chapters.first().map(|row| row.group.clone()),
            Some(head(GroupPick::Unpicked)),
        );
        same(none.shelf.selected.map(|picked| picked.chapters), Some(0));
    });
}

#[test]
fn continue_stays_in_the_language_of_the_last_reading() {
    play(async {
        let stage = book();
        stage.complete(12);
        let screen = stage.open();
        same(stage.action(&screen).await, go_on(22));
    });
}

#[test]
fn with_a_language_chosen_continue_is_its_own_last_reading() {
    play(async {
        let stage = book();
        stage.complete(11);
        stage.complete(22);
        let screen = stage.open();
        stage.settle(&screen).await;
        // Read last in Portuguese.
        same(stage.action(&screen).await, go_on(32));
        screen.set_language(Some(ENGLISH.to_owned()));
        same(stage.action(&screen).await, go_on(21));
    });
}

#[test]
fn with_a_language_not_read_yet_the_button_starts_at_its_first_chapter() {
    play(async {
        let stage = book();
        stage.complete(12);
        stage.choose(ENGLISH);
        let screen = stage.open();
        same(
            stage.action(&screen).await,
            Primary::Start {
                chapter: chapter(11),
            },
        );
    });
}

/// English chapters 1 to 3, the second read for the server and the first on this device, and
/// one Portuguese chapter, read here.
fn partly_read() -> Stage {
    let mut read = text(21, 2.0, ENGLISH);
    read.server_read = ServerRead::Read;
    let chapters = [
        text(11, 1.0, ENGLISH),
        text(12, 1.0, PORTUGUESE),
        read,
        text(31, 3.0, ENGLISH),
    ];
    let stage = Stage::new(Origin::Server, &chapters);
    stage.counts(&[(ENGLISH, 3), (PORTUGUESE, 1)]);
    stage.complete(11);
    stage.complete(12);
    stage
}

#[test]
fn the_count_of_a_chosen_language_is_of_its_chapters_and_names_it() {
    play(async {
        let stage = partly_read();
        let screen = stage.open();
        let every = stage.settle(&screen).await;
        same(every.read_language, None);
        screen.set_language(Some(ENGLISH.to_owned()));
        let english = stage.settle(&screen).await;
        same(english.read, Some(ReadCount { read: 2, total: 3 }));
        same(english.read_language.as_deref(), Some(ENGLISH));
        screen.set_language(Some(PORTUGUESE.to_owned()));
        let portuguese = stage.settle(&screen).await;
        same(portuguese.read, Some(ReadCount { read: 1, total: 1 }));
    });
}

#[test]
fn download_all_queues_the_chosen_language_alone() {
    play(async {
        let stage = book();
        stage.choose(ENGLISH);
        stage.desk.list_in(&[
            (11, ENGLISH),
            (12, PORTUGUESE),
            (21, ENGLISH),
            (22, PORTUGUESE),
            (32, PORTUGUESE),
        ]);
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.act_on_book(Request::Download);
        stage.settle(&screen).await;
        same(
            stage.desk.orders(),
            vec![(Request::Download, these(&[11, 21]))],
        );
    });
}

/// Downloads in two languages on a screen of English alone. The Portuguese ones are of pages
/// not loaded: the cache knows their language.
fn downloaded_in_two() -> Stage {
    let stage = book();
    stage.choose(ENGLISH);
    stage.desk.hold(11, (State::Done, 10));
    stage.desk.hold(12, (State::Done, 20));
    stage.desk.hold(21, (State::Paused, 0));
    stage.desk.hold(22, (State::Paused, 0));
    stage.cache(text(12, 1.0, PORTUGUESE));
    stage.cache(text(22, 2.0, PORTUGUESE));
    stage
}

#[test]
fn the_summary_is_of_the_chosen_language() {
    play(async {
        let stage = downloaded_in_two();
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        let strip = details.shelf.strip.expect("strip");
        same((strip.done, strip.total), (1, Some(2)));
        same(strip.size.get(), 10);
        // The book option still removes every download.
        same(details.shelf.removal.map(|all| all.chapters), Some(4));
    });
}

#[test]
fn the_action_of_the_summary_is_of_the_chosen_language_and_delete_all_of_the_book() {
    play(async {
        let stage = downloaded_in_two();
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.act_on_book(Request::Resume);
        stage.settle(&screen).await;
        // Which chapters those are is read when the order runs.
        same(stage.desk.orders(), vec![(Request::Resume, english())]);
        screen.act_on_book(Request::Delete);
        idle().await;
        let whole = Selection::Book(akira());
        same(stage.desk.orders(), vec![(Request::Delete, whole)]);
    });
}

#[test]
fn turning_the_automatic_download_on_keeps_the_language() {
    play(async {
        let stage = book();
        stage.choose(ENGLISH);
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.set_automatic(Setting::Enabled);
        let details = stage.settle(&screen).await;
        same(details.language.as_deref(), Some(ENGLISH));
    });
}

#[test]
fn a_chapter_counts_as_read_in_its_own_language_alone() {
    let mut tongues = Tongues::default();
    let mut read = text(11, 1.0, ENGLISH);
    read.server_read = ServerRead::Read;
    tongues.learn(&[read.clone(), text(12, 1.0, PORTUGUESE)]);
    let reads = gatuno_book_details::domain::Reads::default();
    same(tongues.read_in(ENGLISH, &reads), 1);
    same(tongues.read_in(PORTUGUESE, &reads), 0);
    // The server took the mark back.
    read.server_read = ServerRead::Unread;
    tongues.learn(&[read]);
    same(tongues.read_in(ENGLISH, &reads), 0);
}

/// Chapter `place` of 1,000 numbers in three languages.
fn of_three(place: u32) -> gatuno_content::Chapter {
    let language = match place % 3 {
        0 => ENGLISH,
        1 => "es",
        _ => PORTUGUESE,
    };
    text(place, f64::from(place / 3), language)
}

fn time_of_grouping(rows: &[ChapterRow]) -> Duration {
    let copy = rows.to_vec();
    let started = Instant::now();
    let done = grouped(copy);
    let spent = started.elapsed();
    assert_eq!(done.len(), rows.len());
    spent
}

/// Prints what the grouping of 1,000 numbers in three languages takes; the bound is loose, as
/// the machines differ.
#[test]
fn grouping_a_thousand_chapters_in_three_languages_is_quick() {
    play(async {
        let list: Vec<_> = (0..3_000_u32).map(of_three).collect();
        let stage = Stage::new(Origin::Server, &list);
        let screen = stage.open();
        let rows = stage.settle(&screen).await.chapters;
        assert_eq!(rows.len(), 3_000);
        let runs = 20_u32;
        let spent: Duration = (0..runs).map(|_| time_of_grouping(&rows)).sum();
        let each = spent / runs;
        println!("grouping 3000 rows: {each:?}");
        assert!(each < Duration::from_millis(100), "{each:?}");
    });
}

/// A first page of English chapter 1 alone, with more to come, of the `total` the server counts.
fn partly_listed() -> Stage {
    let stage = Stage::new(Origin::Server, &[text(11, 1.0, ENGLISH)]);
    stage.later(&[vec![text(21, 2.0, ENGLISH)]]);
    stage.counts(&[(ENGLISH, 300), (PORTUGUESE, 1)]);
    stage.choose(ENGLISH);
    stage
}

#[test]
fn the_count_of_a_language_read_last_is_the_one_of_the_server() {
    play(async {
        let stage = partly_listed();
        stage.reached((2501, ENGLISH), (250, 300));
        let screen = stage.open();
        let details = stage.settle(&screen).await;
        same(
            details.read,
            Some(ReadCount {
                read: 250,
                total: 300,
            }),
        );
    });
}

#[test]
fn no_count_is_shown_for_a_language_until_its_list_is_whole() {
    play(async {
        let stage = partly_listed();
        stage.reached((12, PORTUGUESE), (1, 1));
        stage.mark(11);
        let screen = stage.open();
        same(stage.settle(&screen).await.read, None);
        screen.load_more();
        let whole = stage.settle(&screen).await;
        // The mark of this device counts.
        same(
            whole.read,
            Some(ReadCount {
                read: 1,
                total: 300,
            }),
        );
    });
}

#[test]
fn a_book_in_one_language_does_not_name_it() {
    play(async {
        let stage = Stage::new(Origin::Server, &[text(11, 1.0, ENGLISH)]);
        stage.counts(&[(ENGLISH, 1)]);
        stage.reached((11, ENGLISH), (0, 1));
        let screen = stage.open();
        same(stage.settle(&screen).await.read_language, None);
        let two = book();
        two.reached((11, ENGLISH), (0, 2));
        let screen = two.open();
        let named = two.settle(&screen).await.read_language;
        same(named.as_deref(), Some(ENGLISH));
    });
}

fn english() -> Selection {
    Selection::Language {
        book: akira(),
        language: ENGLISH.to_owned(),
    }
}

#[test]
fn a_pause_ends_the_download_all_of_its_language_that_is_on_its_way() {
    play(async {
        let stage = book();
        stage.choose(ENGLISH);
        stage.desk.list_in(&[(11, ENGLISH), (21, ENGLISH)]);
        stage.desk.hold_lists();
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.act_on_book(Request::Download);
        stage.settle(&screen).await;
        screen.act_on_book(Request::Pause);
        stage.settle(&screen).await;
        stage.desk.let_lists_go();
        stage.settle(&screen).await;
        same(stage.desk.orders(), vec![(Request::Pause, english())]);
    });
}

#[test]
fn a_pause_of_one_language_leaves_a_download_of_every_one_going() {
    play(async {
        let stage = book();
        stage.desk.list_in(&[(11, ENGLISH), (12, PORTUGUESE)]);
        stage.desk.hold_lists();
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.act_on_book(Request::Download);
        screen.set_language(Some(ENGLISH.to_owned()));
        stage.settle(&screen).await;
        screen.act_on_book(Request::Pause);
        stage.settle(&screen).await;
        stage.desk.let_lists_go();
        stage.settle(&screen).await;
        let queued = (Request::Download, these(&[11, 12]));
        same(
            stage.desk.orders(),
            vec![(Request::Pause, english()), queued],
        );
    });
}

/// The device has English chosen and an old list of it, which says the book has `available`.
fn saved_english(available: &[&str]) -> Stage {
    let stage = Stage::new(Origin::Cache, &[text(11, 1.0, ENGLISH)]);
    stage.choose(ENGLISH);
    stage.available(available);
    stage
}

#[test]
fn a_list_renewed_after_a_reconnection_drops_a_language_that_is_gone() {
    play(async {
        let stage = saved_english(&[ENGLISH, PORTUGUESE]);
        let screen = stage.open();
        same(
            stage.settle(&screen).await.language.as_deref(),
            Some(ENGLISH),
        );
        stage.list(Origin::Server, &[text(12, 1.0, PORTUGUESE)]);
        stage.available(&[PORTUGUESE]);
        stage.wake(Cause::Reconnected);
        let renewed = stage.settle(&screen).await;
        same(renewed.language.as_deref(), None);
        same(rows_of(&renewed), chapters(&[12]));
        same(stage.kept(), vec![None]);
    });
}

#[test]
fn a_list_renewed_after_a_reconnection_offers_the_languages_of_the_server() {
    play(async {
        let stage = saved_english(&[ENGLISH]);
        let screen = stage.open();
        same(stage.settle(&screen).await.languages.len(), 0);
        stage.list(Origin::Server, &[text(11, 1.0, ENGLISH)]);
        stage.available(&[ENGLISH, PORTUGUESE]);
        stage.wake(Cause::Reconnected);
        same(stage.settle(&screen).await.languages.len(), 2);
    });
}

#[test]
fn the_button_starts_at_the_first_chapter_of_the_language_chosen_now() {
    play(async {
        let stage = book();
        let screen = stage.open();
        // A descending page does not say which chapter is the first.
        screen.set_order(Order::Desc);
        let start = |number| Primary::Start {
            chapter: chapter(number),
        };
        same(stage.action(&screen).await, start(11));
        screen.set_language(Some(PORTUGUESE.to_owned()));
        same(stage.action(&screen).await, start(12));
    });
}

#[test]
fn a_first_chapter_that_could_not_be_looked_up_is_asked_for_again_in_another_language() {
    play(async {
        let stage = book();
        let screen = stage.open();
        stage.fail_pages(Some(Order::Asc));
        screen.set_order(Order::Desc);
        screen.set_language(Some(ENGLISH.to_owned()));
        same(stage.action(&screen).await, Primary::Unavailable);
        stage.fail_pages(None);
        screen.set_language(Some(PORTUGUESE.to_owned()));
        let start = Primary::Start {
            chapter: chapter(12),
        };
        same(stage.action(&screen).await, start);
    });
}

#[test]
fn the_box_of_a_group_leaves_out_a_chapter_that_cannot_be_picked() {
    play(async {
        let list = [
            text(11, 1.0, ENGLISH),
            processing(text(12, 1.0, PORTUGUESE)),
        ];
        let stage = Stage::new(Origin::Server, &list);
        let screen = stage.open();
        stage.settle(&screen).await;
        // The one that can be picked is picked by its row: the group is whole.
        screen.start_selection(Some(chapter(11)));
        stage.settle(&screen).await;
        screen.toggle_group(&chapter(11));
        let none = stage.settle(&screen).await;
        same(none.shelf.selected.map(|all| all.chapters), Some(0));
        screen.toggle_group(&chapter(11));
        let picked = stage.settle(&screen).await;
        same(picked.shelf.selected.map(|all| all.chapters), Some(1));
    });
}

/// English listed in a first page of chapter 1 alone. Chapter 1 was read, then chapter 250 in
/// English elsewhere, whose language this device does not know.
fn read_far_elsewhere() -> Stage {
    let stage = partly_listed();
    stage.complete(11);
    stage.complete(2501);
    stage
}

#[test]
fn a_chapter_read_in_a_page_not_loaded_is_looked_up_and_continued() {
    play(async {
        let stage = read_far_elsewhere();
        stage.has(followed(2501, Some(2511)));
        stage.reply(2501, Reply::Says(followed(2501, Some(2511))));
        stage.reply(2511, Reply::Says(text(2511, 251.0, ENGLISH)));
        let screen = stage.open();
        same(stage.action(&screen).await, go_on(2511));
        same(stage.asked_by_id(), vec![vec![chapter(2501)]]);
    });
}

#[test]
fn a_chapter_the_server_position_names_is_kept_without_a_lookup() {
    play(async {
        let stage = read_far_elsewhere();
        stage.reached((2501, ENGLISH), (250, 300));
        stage.reply(2501, Reply::Says(followed(2501, Some(2511))));
        stage.reply(2511, Reply::Says(text(2511, 251.0, ENGLISH)));
        let screen = stage.open();
        same(stage.action(&screen).await, go_on(2511));
        same(stage.asked_by_id(), Vec::<Vec<_>>::new());
    });
}

#[test]
fn a_chapter_the_server_does_not_give_leaves_the_last_one_known() {
    play(async {
        let stage = read_far_elsewhere();
        stage.reply(11, Reply::Says(followed(11, Some(21))));
        stage.reply(21, Reply::Says(text(21, 2.0, ENGLISH)));
        let screen = stage.open();
        same(stage.action(&screen).await, go_on(21));
        // Asked for once, not at every change of the screen.
        same(stage.asked_by_id().len(), 1);
    });
}

/// A run of the sync writes rows and wakes the screen, and does so again and again (#568).
#[test]
fn rows_that_keep_arriving_do_not_ask_for_the_same_language_again() {
    play(async {
        let stage = read_far_elsewhere();
        stage.reply(11, Reply::Says(followed(11, Some(21))));
        stage.reply(21, Reply::Says(text(21, 2.0, ENGLISH)));
        let screen = stage.open();
        same(stage.action(&screen).await, go_on(21));
        stage.complete(2501);
        same(stage.action(&screen).await, go_on(21));
        stage.complete(2501);
        same(stage.action(&screen).await, go_on(21));
        same(stage.asked_by_id(), vec![vec![chapter(2501)]]);
    });
}
