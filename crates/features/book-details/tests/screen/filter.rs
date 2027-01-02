//! The groups of a number in several languages and the one language listed (#1044).

use std::time::{Duration, Instant};

use gatuno_book_details::domain::{
    ChapterRow, Details, Group, GroupPick, LanguageOption, Primary, ReadCount, Tongues, grouped,
};
use gatuno_content::{Origin, ServerRead};
use gatuno_downloads::{Request, Selection, Setting, State};

use super::common::{akira, chapter, idle, same};
use super::desk::these;
use super::fakes::{Stage, go_on, play, text};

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
        same(
            stage.desk.orders(),
            vec![(Request::Resume, these(&[11, 21]))],
        );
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
