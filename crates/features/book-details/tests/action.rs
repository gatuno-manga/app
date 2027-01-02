//! The primary action as a table: what is known, what is offered and what is asked.

#![cfg(test)]

use gatuno_book_details::domain::{
    Ask, ChapterRow, Decision, Evidence, Inputs, Learned, Primary, Reading, Reads, Run, decide,
    rows,
};
use gatuno_content::{Chapter, ChapterKind, ChapterPage, Neighbours, ScrapingStatus, ServerRead};
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{ChapterProgress, Completion, Save, Target};

fn named(number: u32) -> ChapterId {
    ChapterId::new(&format!("c0000000-0000-4000-8000-{number:012}")).expect("id")
}

fn book() -> BookId {
    BookId::new("123e4567-e89b-12d3-a456-426614174001").expect("id")
}

/// Chapter `number` at `index` in `language`, ready.
fn chapter(number: u32, index: f64, language: &str) -> Chapter {
    Chapter {
        chapter_id: named(number),
        book_id: book(),
        title: None,
        index,
        language_code: language.to_owned(),
        kind: ChapterKind::Text,
        status: Some(ScrapingStatus::Ready),
        neighbours: None,
        server_read: ServerRead::Unknown,
    }
}

/// Chapter `number` at `index`, of page images; [`chapter`] gives a text.
fn images(number: u32, index: f64) -> Chapter {
    Chapter {
        kind: ChapterKind::Image,
        ..chapter(number, index, "en")
    }
}

fn processing(mut chapter: Chapter) -> Chapter {
    chapter.status = Some(ScrapingStatus::Processing);
    chapter
}

fn before(mut chapter: Chapter, next: Option<u32>) -> Chapter {
    chapter.neighbours = Some(Neighbours {
        previous: None,
        next: next.map(named),
    });
    chapter
}

/// Pages 1 to 10 of chapter `number`, left at `page`: the last one completes it.
fn saved(number: u32, page: u32) -> ChapterProgress {
    let target = Target {
        book: book(),
        chapter: named(number),
        kind: ChapterKind::Image,
        total_pages: Some(10),
    };
    ChapterProgress::after(
        None,
        &Save {
            target,
            page,
            furthest: page,
        },
    )
}

fn page(chapters: &[Chapter]) -> ChapterPage {
    ChapterPage {
        chapters: chapters.to_vec(),
        next_cursor: None,
        available_languages: Vec::new(),
    }
}

/// What is known in a case; nothing by default.
#[derive(Default)]
struct Case {
    last: Option<ChapterProgress>,
    /// The rows of other chapters.
    others: Vec<ChapterProgress>,
    learned: Learned,
    listed: Vec<Chapter>,
    run: Option<Run>,
    cached: Vec<Chapter>,
}

impl Case {
    fn completed(number: u32) -> Self {
        Self {
            last: Some(saved(number, 9)),
            ..Self::default()
        }
    }

    /// A list the server answered.
    fn served(mut self, run: Run, chapters: &[Chapter]) -> Self {
        self.learned.take_page(&page(chapters));
        self.listed = chapters.to_vec();
        self.run = Some(run);
        self
    }

    /// A list the cache answered.
    fn kept(mut self, chapters: &[Chapter]) -> Self {
        self.listed = chapters.to_vec();
        self
    }

    fn cached(mut self, chapters: &[Chapter]) -> Self {
        self.cached = chapters.to_vec();
        self
    }

    /// A chapter the server answered on its own.
    fn told(mut self, chapter: &Chapter) -> Self {
        self.learned.take_chapter(chapter);
        self
    }

    fn decision(&self) -> Decision {
        let progress: Vec<_> = self.last.iter().chain(&self.others).cloned().collect();
        decide(&Evidence {
            progress: &progress,
            learned: &self.learned,
            listed: &self.listed,
            run: self.run.unwrap_or(Run::Gapped),
            before: &[],
            cached: &self.cached,
        })
    }

    fn gives(&self, primary: Primary, ask: Ask) {
        assert_eq!(self.decision(), Decision { primary, ask });
    }
}

fn go_on(number: u32) -> Primary {
    Primary::Continue {
        chapter: named(number),
        page: 0,
    }
}

fn begin(number: u32) -> Primary {
    Primary::Start {
        chapter: named(number),
    }
}

/// Two languages: Portuguese has 1, 2 and 3 (ids 1, 2, 3), English ends at 2 (ids 11, 12).
fn two_languages() -> [Chapter; 5] {
    [
        chapter(11, 1.0, "en"),
        chapter(1, 1.0, "pt-BR"),
        chapter(12, 2.0, "en"),
        chapter(2, 2.0, "pt-BR"),
        chapter(3, 3.0, "pt-BR"),
    ]
}

#[test]
fn the_next_chapter_is_the_one_of_the_same_language() {
    let list = two_languages();
    let after = |number| Case::completed(number).served(Run::Unbroken, &list);
    after(1).gives(go_on(2), Ask::Nothing);
    after(11).gives(go_on(12), Ask::Nothing);
    after(2).gives(go_on(3), Ask::Nothing);
}

#[test]
fn a_language_that_ends_earlier_is_finished_and_does_not_switch() {
    let list = two_languages();
    let case = Case::completed(12).served(Run::Unbroken, &list);
    case.gives(Primary::Unavailable, Ask::Chapter(named(12)));
    case.told(&before(chapter(12, 2.0, "en"), None))
        .gives(Primary::Finished, Ask::Nothing);
}

#[test]
fn the_end_of_a_list_is_never_the_last_chapter() {
    let list = [chapter(1, 1.0, "en"), chapter(2, 2.0, "en")];
    let case = Case::completed(2).served(Run::Unbroken, &list);
    case.gives(Primary::Unavailable, Ask::Chapter(named(2)));
    case.told(&before(chapter(2, 2.0, "en"), Some(3)))
        .told(&chapter(3, 3.0, "en"))
        .gives(go_on(3), Ask::Nothing);
}

#[test]
fn a_list_with_gaps_says_nothing_of_what_follows() {
    let list = [chapter(1, 1.0, "en"), chapter(5, 5.0, "en")];
    Case::completed(1)
        .kept(&list)
        .gives(Primary::Unavailable, Ask::Chapter(named(1)));
}

#[test]
fn a_cached_neighbour_is_offered_and_still_asked_for() {
    let list = [chapter(1, 1.0, "en"), chapter(5, 5.0, "en")];
    let cached = [
        before(chapter(1, 1.0, "en"), Some(2)),
        chapter(2, 2.0, "en"),
    ];
    Case::completed(1)
        .kept(&list)
        .cached(&cached)
        .gives(go_on(2), Ask::Chapter(named(1)));
}

#[test]
fn a_cached_last_chapter_is_not_finished_until_the_server_says_so() {
    let cached = [before(chapter(3, 3.0, "en"), None)];
    let case = Case::completed(3).cached(&cached);
    case.gives(Primary::Unavailable, Ask::Chapter(named(3)));
    let case = case.told(&before(chapter(3, 3.0, "en"), None));
    case.gives(Primary::Finished, Ask::Nothing);
}

#[test]
fn the_word_of_the_server_wins_over_a_cached_neighbour_and_over_the_places_in_the_list() {
    let cached = [
        before(chapter(1, 1.0, "en"), Some(3)),
        chapter(3, 3.0, "en"),
    ];
    let list = [chapter(1, 1.0, "en"), chapter(3, 3.0, "en")];
    let said = before(chapter(1, 1.0, "en"), Some(2));
    Case::completed(1)
        .cached(&cached)
        .served(Run::Unbroken, &list)
        .told(&said)
        .told(&chapter(2, 2.0, "en"))
        .gives(go_on(2), Ask::Nothing);
}

#[test]
fn a_list_that_goes_on_wins_over_the_word_that_nothing_follows() {
    let list = [chapter(1, 1.0, "en"), chapter(2, 2.0, "en")];
    Case::completed(1)
        .told(&before(chapter(1, 1.0, "en"), None))
        .served(Run::Unbroken, &list)
        .gives(go_on(2), Ask::Nothing);
}

#[test]
fn a_next_chapter_of_unknown_status_is_asked_for_before_it_is_offered() {
    let case = Case::completed(1).told(&before(chapter(1, 1.0, "en"), Some(2)));
    case.gives(Primary::Unavailable, Ask::Chapter(named(2)));
    Case::completed(1)
        .told(&before(chapter(1, 1.0, "en"), Some(2)))
        .told(&processing(chapter(2, 2.0, "en")))
        .gives(Primary::Unavailable, Ask::Nothing);
    case.told(&chapter(2, 2.0, "en"))
        .gives(go_on(2), Ask::Nothing);
}

#[test]
fn a_cached_status_is_asked_for_again_and_the_server_corrects_it() {
    let stale = [processing(chapter(2, 2.0, "en"))];
    let case = Case::completed(1)
        .told(&before(chapter(1, 1.0, "en"), Some(2)))
        .cached(&stale);
    case.gives(Primary::Unavailable, Ask::Chapter(named(2)));
    case.told(&chapter(2, 2.0, "en"))
        .gives(go_on(2), Ask::Nothing);
}

#[test]
fn the_first_chapter_is_the_lowest_and_a_tie_goes_to_the_first_language_code() {
    let mut case = Case::default();
    case.gives(Primary::Unavailable, Ask::First);
    let mut chapters = two_languages();
    case.learned.take_first_page(&page(&chapters));
    case.gives(begin(11), Ask::Nothing);
    chapters.reverse();
    case.learned.take_first_page(&page(&chapters));
    case.gives(begin(11), Ask::Nothing);
}

#[test]
fn a_first_chapter_that_is_not_ready_is_asked_for_again_only_after_a_refresh() {
    let first = processing(chapter(1, 1.0, "en"));
    let mut case = Case::default();
    case.learned
        .take_first_page(&page(&[first.clone(), chapter(2, 2.0, "en")]));
    case.gives(Primary::Unavailable, Ask::Nothing);
    case.learned.refresh();
    let case = case.kept(&[first]);
    case.gives(Primary::Unavailable, Ask::Chapter(named(1)));
    case.told(&chapter(1, 1.0, "en"))
        .gives(begin(1), Ask::Nothing);
}

#[test]
fn a_book_with_no_chapter_offers_nothing_until_it_is_asked_again() {
    let mut case = Case::default();
    case.learned.take_first_page(&page(&[]));
    case.gives(Primary::Unavailable, Ask::Nothing);
    case.learned.refresh();
    case.gives(Primary::Unavailable, Ask::First);
}

/// Chapter 4, completed and then left at `page`.
fn read_again(page: u32) -> ChapterProgress {
    let save = Save {
        target: Target {
            book: book(),
            chapter: named(4),
            kind: ChapterKind::Image,
            total_pages: Some(10),
        },
        page,
        furthest: page,
    };
    ChapterProgress::after(Some(&saved(4, 9)), &save)
}

#[test]
fn a_completed_chapter_that_is_read_again_is_continued_until_it_is_finished_again() {
    let case = |row| Case {
        last: Some(row),
        ..Case::default()
    };
    let resume = Primary::Continue {
        chapter: named(4),
        page: 3,
    };
    case(read_again(3)).gives(resume, Ask::Chapter(named(4)));
    case(read_again(9))
        .told(&before(chapter(4, 4.0, "en"), Some(5)))
        .told(&chapter(5, 5.0, "en"))
        .gives(go_on(5), Ask::Nothing);
}

#[test]
fn the_next_chapter_is_continued_where_it_was_left() {
    let list = [
        chapter(1, 1.0, "en"),
        chapter(2, 2.0, "en"),
        chapter(3, 3.0, "en"),
    ];
    let case = |others| {
        let case = Case::completed(1).served(Run::Unbroken, &list);
        Case { others, ..case }
    };
    let left = Primary::Continue {
        chapter: named(2),
        page: 6,
    };
    case(vec![saved(3, 4), saved(2, 6)]).gives(left, Ask::Nothing);
    case(vec![saved(3, 4)]).gives(go_on(2), Ask::Nothing);
    case(vec![saved(2, 9)]).gives(go_on(2), Ask::Nothing);
}

#[test]
fn a_completed_chapter_with_no_known_total_is_finished() {
    let row = ChapterProgress {
        page: 0,
        total_pages: None,
        ..saved(1, 9)
    };
    let case = Case {
        last: Some(row),
        ..Case::default()
    };
    case.told(&before(images(1, 1.0), Some(2)))
        .told(&images(2, 2.0))
        .gives(go_on(2), Ask::Nothing);
}

#[test]
fn a_chapter_being_read_is_continued_unless_it_is_known_not_to_open() {
    let resume = || Primary::Continue {
        chapter: named(4),
        page: 3,
    };
    let case = || Case {
        last: Some(saved(4, 3)),
        ..Case::default()
    };
    let not_ready = processing(chapter(4, 4.0, "en"));
    case().gives(resume(), Ask::Chapter(named(4)));
    case()
        .cached(std::slice::from_ref(&not_ready))
        .gives(Primary::Unavailable, Ask::Chapter(named(4)));
    case()
        .told(&not_ready)
        .gives(Primary::Unavailable, Ask::Nothing);
    case()
        .told(&chapter(4, 4.0, "en"))
        .gives(resume(), Ask::Nothing);
}

/// The row of text chapter 1 as a save of the app leaves it: `page` of `total`, having reached
/// `furthest` (the total for the end of the text).
fn text_row((page, total, furthest): (u32, u32, u32)) -> ChapterProgress {
    let target = Target {
        book: book(),
        chapter: named(1),
        kind: ChapterKind::Text,
        total_pages: Some(total),
    };
    let save = Save {
        target,
        page,
        furthest,
    };
    ChapterProgress::after(None, &save)
}

/// What the book page says of chapter 1 of `listed` with `row`, and what its button offers.
fn page_of_the_book(listed: &[Chapter], row: &ChapterProgress) -> (Reading, u32, Primary) {
    let reads = Reads {
        progress: vec![row.clone()],
        marks: Vec::new(),
        position: None,
    };
    let inputs = Inputs {
        chapters: listed,
        reads: &reads,
        downloads: &[],
    };
    let first: Option<ChapterRow> = rows(&inputs).into_iter().next();
    let first = first.expect("a row");
    let case = Case {
        last: Some(row.clone()),
        ..Case::default()
    };
    let decision = case.served(Run::Unbroken, listed).decision();
    (first.reading, first.open_at, decision.primary)
}

fn texts() -> [Chapter; 2] {
    [chapter(1, 1.0, "en"), chapter(2, 2.0, "en")]
}

fn resumed(page: u32) -> Primary {
    Primary::Continue {
        chapter: named(1),
        page,
    }
}

#[test]
fn a_text_at_the_last_of_its_two_pages_is_not_read_before_its_end() {
    let found = page_of_the_book(&texts(), &text_row((1, 2, 1)));
    assert_eq!(found, (Reading::Started { page: 1 }, 1, resumed(1)));
}

#[test]
fn a_text_of_one_page_that_was_only_opened_is_not_read() {
    let found = page_of_the_book(&texts(), &text_row((0, 1, 0)));
    assert_eq!(found, (Reading::Started { page: 0 }, 0, resumed(0)));
}

#[test]
fn a_text_read_to_its_end_opens_at_the_top_and_the_next_one_is_offered() {
    let found = page_of_the_book(&texts(), &text_row((1, 2, 2)));
    assert_eq!(found, (Reading::Completed { page: 1 }, 0, go_on(2)));
}

#[test]
fn a_text_row_of_the_website_opens_at_its_kept_page() {
    let row = ChapterProgress {
        total_pages: None,
        ..text_row((3, 5, 3))
    };
    let found = page_of_the_book(&texts(), &row);
    assert_eq!(found, (Reading::Started { page: 3 }, 3, resumed(3)));
}

#[test]
fn an_image_chapter_at_its_last_page_is_finished_without_being_completed() {
    let row = ChapterProgress {
        page: 9,
        completion: Completion::Reading,
        ..saved(1, 3)
    };
    let listed = [images(1, 1.0), images(2, 2.0)];
    let found = page_of_the_book(&listed, &row);
    assert_eq!(found, (Reading::Read { page: 9 }, 0, go_on(2)));
}

#[test]
fn a_chapter_nothing_is_known_of_is_continued_and_asked_for() {
    let case = Case {
        last: Some(text_row((1, 2, 1))),
        ..Case::default()
    };
    case.gives(resumed(1), Ask::Chapter(named(1)));
}
