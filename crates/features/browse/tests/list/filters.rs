//! The filter sheet: the draft against the applied filter, and the chips (`BOOK-C5`, `BOOK-C6`).

use std::time::Duration;

use gatuno_browse::domain::{
    ActiveFilter, Filter, FilterEdit, Label, Load, More, Pick, SensitiveClass, TagPick,
};
use gatuno_content::{BookType, Logic, Publication, PublicationOperator, SensitiveContent};

use crate::common::{Harness, debounced, idle, label_id, load, open, pass, run, sheet};

fn manga() -> FilterEdit {
    FilterEdit::Type(BookType::Manga, Pick::Chosen)
}

fn tag(number: u32, pick: TagPick) -> FilterEdit {
    FilterEdit::Tag(label_id(number), pick)
}

fn label(number: u32, name: &str) -> Label {
    Label {
        label_id: label_id(number),
        name: Some(name.to_owned()),
    }
}

/// Opens the sheet with its lists and makes the edits.
async fn draft(harness: &Harness, edits: &[FilterEdit]) {
    harness.screen.open_filters();
    idle().await;
    for edit in edits {
        harness.screen.edit_filter(edit);
    }
}

/// As [`draft`], and applies it.
async fn apply(harness: &Harness, edits: &[FilterEdit]) {
    draft(harness, edits).await;
    harness.screen.apply_filters();
    idle().await;
}

#[test]
fn a_draft_changes_nothing_in_the_list() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        draft(&harness, &[manga(), FilterEdit::Year(Some(1997))]).await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 40, "the list stays under the sheet");
        assert_eq!(state.query.filter, Filter::default());
        assert!(state.active.is_empty());
        assert_eq!(sheet(&harness).chosen.len(), 2);
        assert_eq!(harness.server.pages(), [1, 2]);
    });
}

#[test]
fn apply_closes_the_sheet_and_restarts_once_and_the_next_page_has_the_filter() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        draft(&harness, &[manga(), FilterEdit::Year(Some(1997))]).await;
        harness.screen.apply_filters();
        let state = harness.screen.state();
        assert_eq!((state.sheet, state.load), (None, Load::Loading));
        assert!(state.books.is_empty());
        assert_eq!(state.active.len(), 2);
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2, 1], "asked once, from page 1");
        assert_eq!(load(&harness), Load::Ready(More::Available));
        harness.screen.load_more();
        idle().await;
        let asked = harness.server.requests();
        let last = asked.last().expect("a request");
        assert_eq!((last.page, last.types.len()), (2, 1));
    });
}

#[test]
fn cancel_forgets_the_draft_and_the_next_one_starts_from_the_applied_filter() {
    run(async {
        let harness = open().await;
        apply(&harness, &[manga()]).await;
        draft(&harness, &[FilterEdit::Year(Some(2001))]).await;
        harness.screen.cancel_filters();
        assert_eq!(harness.screen.state().sheet, None);
        harness.screen.open_filters();
        let opened = sheet(&harness).draft;
        assert_eq!((opened.year, opened.types), (None, vec![BookType::Manga]));
        idle().await;
        assert_eq!(harness.server.pages(), [1, 1], "only the apply asked");
    });
}

#[test]
fn clear_empties_the_draft_and_the_list_follows_on_apply() {
    run(async {
        let harness = open().await;
        apply(&harness, &[manga(), FilterEdit::TagLogic(Logic::Any)]).await;
        harness.screen.open_filters();
        harness.screen.clear_filters();
        assert_eq!(sheet(&harness).draft, Filter::default());
        assert!(sheet(&harness).chosen.is_empty());
        assert_eq!(harness.screen.state().active.len(), 1, "still applied");
        idle().await;
        assert_eq!(harness.server.pages(), [1, 1]);
        harness.screen.apply_filters();
        idle().await;
        assert!(harness.screen.state().active.is_empty());
        assert_eq!(harness.server.pages(), [1, 1, 1]);
    });
}

#[test]
fn opening_an_open_sheet_keeps_the_draft_and_nothing_is_edited_with_it_closed() {
    run(async {
        let harness = open().await;
        harness.screen.edit_filter(&manga());
        harness.screen.clear_filters();
        harness.screen.apply_filters();
        assert_eq!(harness.screen.state().sheet, None);
        draft(&harness, &[manga()]).await;
        harness.screen.open_filters();
        assert_eq!(sheet(&harness).draft.types, [BookType::Manga]);
        idle().await;
        assert_eq!(harness.server.pages(), [1]);
    });
}

#[test]
fn a_draft_that_asks_for_the_same_books_loads_nothing() {
    run(async {
        let harness = open().await;
        let both = [tag(1, TagPick::Included), tag(2, TagPick::Included)];
        apply(&harness, &both).await;
        let edits = [
            tag(1, TagPick::Off),
            tag(1, TagPick::Included),
            FilterEdit::Operator(PublicationOperator::Before),
            FilterEdit::AuthorLogic(Logic::Any),
        ];
        apply(&harness, &edits).await;
        assert_eq!(harness.server.pages(), [1, 1]);
        assert_eq!(harness.screen.state().books.len(), 20, "the books stay");
        harness.screen.open_filters();
        let kept = sheet(&harness).draft;
        assert_eq!(kept.operator, PublicationOperator::Before);
        assert_eq!(kept.authors.logic, Logic::Any);
        harness
            .screen
            .edit_filter(&FilterEdit::TagLogic(Logic::Any));
        harness.screen.apply_filters();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 1, 1], "two tags, another logic");
    });
}

#[test]
fn applying_during_a_debounce_asks_once_for_the_text_and_the_filter() {
    run(async {
        let harness = open().await;
        harness.screen.open_filters();
        harness.screen.search("book 4");
        harness.screen.edit_filter(&manga());
        harness.screen.apply_filters();
        idle().await;
        debounced().await;
        let asked = harness.server.requests();
        assert_eq!(asked.len(), 2, "the debounce did not ask again");
        let last = asked.last().expect("a request");
        assert_eq!(last.search.as_deref(), Some("book 4"));
        assert_eq!(last.types, [BookType::Manga]);
    });
}

#[test]
fn closing_the_sheet_during_a_debounce_leaves_the_search_alone() {
    run(async {
        for finish in [
            gatuno_browse::application::Screen::cancel_filters,
            gatuno_browse::application::Screen::apply_filters,
        ] {
            let harness = open().await;
            harness.screen.open_filters();
            harness.screen.search("book 4");
            finish(&harness.screen);
            idle().await;
            assert_eq!(harness.server.pages(), [1], "the debounce still waits");
            debounced().await;
            assert_eq!(harness.screen.state().books.len(), 6);
        }
    });
}

#[test]
fn an_answer_to_the_old_filter_never_shows_after_apply() {
    run(async {
        let harness = open().await;
        harness.server.slow_for("", Duration::from_secs(5));
        harness.screen.load_more();
        idle().await;
        apply(&harness, &[manga()]).await;
        pass(Duration::from_secs(4)).await;
        assert!(harness.screen.state().books.is_empty());
        pass(Duration::from_secs(2)).await;
        assert_eq!(harness.screen.state().books.len(), 20, "page 1 alone");
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

/// One edit of each part of the filter, not in the order of the chips.
fn every_part() -> [FilterEdit; 7] {
    [
        FilterEdit::Sensitive(SensitiveClass::Gore, Pick::Chosen),
        FilterEdit::Author(label_id(11), Pick::Chosen),
        tag(2, TagPick::Excluded),
        tag(1, TagPick::Included),
        FilterEdit::Year(Some(1997)),
        FilterEdit::Operator(PublicationOperator::AtLeast),
        manga(),
    ]
}

#[test]
fn the_active_list_has_every_value_with_the_names_of_its_ids() {
    run(async {
        let harness = open().await;
        apply(&harness, &every_part()).await;
        let year = Publication {
            year: 1997,
            operator: PublicationOperator::AtLeast,
        };
        let wanted = [
            ActiveFilter::Type(BookType::Manga),
            ActiveFilter::Year(year),
            ActiveFilter::IncludedTag(label(1, "Action")),
            ActiveFilter::ExcludedTag(label(2, "Drama")),
            ActiveFilter::Author(label(11, "Otomo")),
            ActiveFilter::Sensitive(SensitiveClass::Gore),
        ];
        assert_eq!(harness.screen.state().active, wanted);
    });
}

/// Taps the first chip twice: it goes at once, and the list restarts once.
async fn tap_the_first_chip(harness: &Harness) {
    let (before, asked) = (harness.screen.state().active, harness.server.pages().len());
    let chip = before.first().expect("a chip");
    harness.screen.remove_filter(chip);
    harness.screen.remove_filter(chip);
    assert_eq!(harness.screen.state().active, before[1..]);
    assert_eq!(load(harness), Load::Loading);
    idle().await;
    assert_eq!(harness.server.pages().len(), asked.saturating_add(1));
}

#[test]
fn removing_a_chip_applies_at_once_and_a_second_tap_does_nothing() {
    run(async {
        let harness = open().await;
        apply(&harness, &every_part()).await;
        for _ in 0..6 {
            tap_the_first_chip(&harness).await;
        }
        let asked = harness.server.requests();
        assert_eq!(
            asked.first(),
            asked.last(),
            "nothing is left in the request"
        );
    });
}

#[test]
fn a_chip_is_removed_by_its_id_whatever_name_it_had() {
    run(async {
        let harness = open().await;
        apply(&harness, &[tag(1, TagPick::Included)]).await;
        let old = Label {
            label_id: label_id(1),
            name: None,
        };
        harness
            .screen
            .remove_filter(&ActiveFilter::ExcludedTag(old.clone()));
        assert_eq!(
            harness.screen.state().active.len(),
            1,
            "it is not an excluded one"
        );
        harness
            .screen
            .remove_filter(&ActiveFilter::IncludedTag(old));
        assert!(harness.screen.state().active.is_empty());
    });
}

#[test]
fn removing_a_chip_leaves_an_open_draft_as_it_is() {
    run(async {
        let harness = open().await;
        apply(&harness, &[manga()]).await;
        harness.screen.open_filters();
        harness
            .screen
            .remove_filter(&ActiveFilter::Type(BookType::Manga));
        assert!(harness.screen.state().active.is_empty());
        assert_eq!(sheet(&harness).draft.types, [BookType::Manga]);
    });
}

#[test]
fn a_tag_is_included_or_excluded_never_both_and_each_value_is_held_once() {
    run(async {
        let harness = open().await;
        let edits = [
            tag(1, TagPick::Included),
            tag(1, TagPick::Excluded),
            tag(1, TagPick::Excluded),
            manga(),
            manga(),
            FilterEdit::Type(BookType::Other, Pick::Chosen),
        ];
        draft(&harness, &edits).await;
        let made = sheet(&harness).draft;
        assert!(made.tags.ids.is_empty());
        assert_eq!(made.excluded_tags.ids, [label_id(1)]);
        assert_eq!(made.types, [BookType::Manga, BookType::Other]);
        harness.screen.edit_filter(&tag(1, TagPick::Off));
        assert!(sheet(&harness).draft.excluded_tags.ids.is_empty());
    });
}

#[test]
fn a_year_the_server_refuses_is_no_year_and_the_sheet_says_which() {
    run(async {
        let harness = open().await;
        for (asked, held, refused) in [
            (Some(0), None, Some(0)),
            (Some(1), Some(1), None),
            (Some(9999), Some(9999), None),
            (Some(10_000), None, Some(10_000)),
            (None, None, None),
        ] {
            draft(&harness, &[FilterEdit::Year(asked)]).await;
            let open = sheet(&harness);
            assert_eq!(open.draft.year, held, "{asked:?}");
            assert_eq!(open.refused_year, refused, "{asked:?}");
        }
    });
}

#[test]
fn a_refused_year_stays_until_the_year_changes_or_the_draft_goes() {
    run(async {
        let harness = open().await;
        let refused = || sheet(&harness).refused_year;
        draft(&harness, &[FilterEdit::Year(Some(0)), manga()]).await;
        assert_eq!(refused(), Some(0), "another edit leaves it");
        harness.screen.clear_filters();
        assert_eq!(refused(), None);
        draft(&harness, &[FilterEdit::Year(Some(0))]).await;
        harness.screen.cancel_filters();
        harness.screen.open_filters();
        assert_eq!(refused(), None);
        draft(&harness, &[FilterEdit::Year(Some(10_000)), manga()]).await;
        harness.screen.apply_filters();
        idle().await;
        let asked = harness.server.requests();
        let last = asked.last().expect("a request");
        assert_eq!((last.publication, last.types.len()), (None, 1));
        harness.screen.open_filters();
        assert_eq!(refused(), None);
    });
}

fn gore() -> FilterEdit {
    FilterEdit::Sensitive(SensitiveClass::Gore, Pick::Chosen)
}

/// Changes the sensitive-content setting.
async fn set(harness: &Harness, value: SensitiveContent) {
    let done = harness.settings.set_sensitive_content(value);
    done.expect("value");
    idle().await;
}

#[test]
fn hiding_sensitive_content_takes_the_chosen_classes_out_and_reloads_once() {
    run(async {
        let harness = open().await;
        apply(&harness, &[gore(), manga()]).await;
        draft(&harness, &[FilterEdit::Year(Some(1997))]).await;
        set(&harness, SensitiveContent::Hidden).await;
        assert_eq!(harness.server.pages(), [1, 1, 1], "one reload");
        let state = harness.screen.state();
        assert_eq!(state.active, [ActiveFilter::Type(BookType::Manga)]);
        let open = sheet(&harness);
        assert!(open.draft.sensitive.is_empty());
        assert_eq!(open.draft.year, Some(1997), "the rest of the draft stays");
    });
}

#[test]
fn the_classes_are_on_offer_only_while_sensitive_content_is_shown() {
    run(async {
        let harness = open().await;
        apply(&harness, &[gore()]).await;
        harness.screen.open_filters();
        assert_eq!(sheet(&harness).classes, SensitiveClass::ALL);
        set(&harness, SensitiveContent::Hidden).await;
        assert!(sheet(&harness).classes.is_empty());
        harness.screen.edit_filter(&gore());
        assert!(sheet(&harness).draft.sensitive.is_empty(), "not on offer");
        set(&harness, SensitiveContent::Shown).await;
        assert_eq!(sheet(&harness).classes, SensitiveClass::ALL);
        let asked = harness.server.requests();
        let last = asked.last().expect("a request");
        assert!(last.sensitive_content.is_empty(), "it does not come back");
    });
}

#[test]
fn a_closed_screen_takes_no_filter_command() {
    run(async {
        let harness = open().await;
        harness.screen.close();
        let before = harness.screen.state();
        draft(&harness, &[manga()]).await;
        harness.screen.apply_filters();
        idle().await;
        assert_eq!(harness.screen.state(), before);
        assert_eq!(harness.server.pages(), [1]);
        assert!(harness.labels.asked().is_empty());
    });
}
