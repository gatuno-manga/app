//! The tag and author lists behind the filter: loading, failing and changing user.

use std::time::Duration;

use gatuno_browse::domain::{
    ActiveFilter, Failure, FilterEdit, Label, LabelKind, Options, Pick, Query, Reach, TagPick,
};
use gatuno_content::{ContentError, Origin};
use gatuno_core::ErrorCode;

use crate::common::{
    Harness, Told, USER_A, USER_B, idle, label_id, labels, open, open_told, pass, run, sheet,
};

const BOTH: [LabelKind; 2] = [LabelKind::Tags, LabelKind::Authors];

fn names(options: &Options) -> Vec<String> {
    match options {
        Options::Ready(found) => found.iter().map(|each| each.name.clone()).collect(),
        Options::Loading | Options::Failed(_) => Vec::new(),
    }
}

fn include(number: u32) -> FilterEdit {
    FilterEdit::Tag(label_id(number), TagPick::Included)
}

/// Opens the sheet, includes the tag 1 and applies it.
async fn with_tag(harness: &Harness) {
    harness.screen.open_filters();
    idle().await;
    harness.screen.edit_filter(&include(1));
    harness.screen.apply_filters();
    idle().await;
}

/// The tag of the one chip.
fn chip(harness: &Harness) -> Label {
    match harness.screen.state().active.as_slice() {
        [ActiveFilter::IncludedTag(tag)] => tag.clone(),
        other => panic!("not one tag: {other:?}"),
    }
}

#[test]
fn the_lists_load_when_the_sheet_opens_and_are_asked_for_once() {
    run(async {
        let harness = open().await;
        assert!(harness.labels.asked().is_empty(), "not before the sheet");
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        assert_eq!(sheet(&harness).tags, Options::Loading);
        harness.screen.cancel_filters();
        harness.screen.open_filters();
        pass(Duration::from_secs(2)).await;
        assert_eq!(names(&sheet(&harness).tags), ["Action", "Drama", "Horror"]);
        assert_eq!(names(&sheet(&harness).authors), ["Otomo", "Toriyama"]);
        harness.screen.cancel_filters();
        harness.screen.open_filters();
        idle().await;
        assert_eq!(harness.labels.asked(), BOTH);
    });
}

#[test]
fn an_option_that_is_not_in_the_list_cannot_be_chosen() {
    run(async {
        let harness = open().await;
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        harness.screen.edit_filter(&include(1));
        assert!(sheet(&harness).draft.tags.ids.is_empty(), "still loading");
        pass(Duration::from_secs(2)).await;
        harness.screen.edit_filter(&include(99));
        let author = FilterEdit::Author(label_id(1), Pick::Chosen);
        harness.screen.edit_filter(&author);
        assert!(sheet(&harness).chosen.is_empty());
        harness.screen.edit_filter(&include(1));
        assert_eq!(sheet(&harness).draft.tags.ids, [label_id(1)]);
    });
}

#[test]
fn a_list_that_fails_says_why_and_retry_asks_for_it_alone() {
    run(async {
        let harness = open().await;
        let refused = Err(ContentError::Failed(ErrorCode::ServerError));
        harness.labels.answer(LabelKind::Tags, refused);
        harness.screen.open_filters();
        idle().await;
        let failed = Options::Failed(Failure::Code(ErrorCode::ServerError));
        assert_eq!(sheet(&harness).tags, failed);
        assert_eq!(names(&sheet(&harness).authors), ["Otomo", "Toriyama"]);
        let found = labels(Origin::Server, &[(1, "Action")]);
        harness.labels.answer(LabelKind::Tags, found);
        harness.screen.retry_options();
        assert_eq!(sheet(&harness).tags, Options::Loading);
        idle().await;
        assert_eq!(names(&sheet(&harness).tags), ["Action"]);
        let asked = [LabelKind::Tags, LabelKind::Authors, LabelKind::Tags];
        assert_eq!(harness.labels.asked(), asked);
    });
}

#[test]
fn a_list_that_was_never_saved_fails_as_offline() {
    run(async {
        let harness = open().await;
        harness
            .labels
            .answer(LabelKind::Tags, Err(ContentError::Offline));
        harness.screen.open_filters();
        idle().await;
        assert_eq!(sheet(&harness).tags, Options::Failed(Failure::Offline));
        assert_eq!(names(&sheet(&harness).authors).len(), 2);
    });
}

#[test]
fn a_saved_list_is_asked_for_again_on_the_next_opening_and_a_failure_takes_nothing() {
    run(async {
        let harness = open().await;
        let (authors, saved) = (LabelKind::Authors, labels(Origin::Cache, &[(11, "Otomo")]));
        harness.labels.answer(authors, saved);
        harness.screen.open_filters();
        idle().await;
        harness.screen.cancel_filters();
        harness.labels.answer(authors, Err(ContentError::Offline));
        harness.screen.open_filters();
        assert_eq!(
            names(&sheet(&harness).authors),
            ["Otomo"],
            "stays meanwhile"
        );
        idle().await;
        assert_eq!(names(&sheet(&harness).authors), ["Otomo"]);
        let asked = [LabelKind::Tags, authors, authors];
        assert_eq!(harness.labels.asked(), asked);
    });
}

/// A sheet whose draft has the tags 1 (applied too) and 2, and then another user, who sees the
/// tag 1 alone, under another name.
async fn change_of_user() -> Harness {
    let harness = open().await;
    with_tag(&harness).await;
    harness.screen.open_filters();
    harness.screen.edit_filter(&include(2));
    harness.labels.slow(Duration::from_secs(1));
    let theirs = labels(Origin::Server, &[(1, "Ação")]);
    harness.labels.answer(LabelKind::Tags, theirs);
    harness.scope.move_to(2, Some(USER_B));
    idle().await;
    harness
}

#[test]
fn a_change_of_user_drops_the_names_and_the_options_at_once() {
    run(async {
        let harness = change_of_user().await;
        assert_eq!(chip(&harness).name, None, "no name of the old user");
        let open = sheet(&harness);
        assert_eq!(
            (open.tags, open.authors),
            (Options::Loading, Options::Loading)
        );
        pass(Duration::from_secs(2)).await;
        assert_eq!(chip(&harness).name.as_deref(), Some("Ação"));
    });
}

#[test]
fn a_chosen_tag_the_new_user_does_not_have_stays_without_a_name_and_can_be_taken_out() {
    run(async {
        let harness = change_of_user().await;
        pass(Duration::from_secs(2)).await;
        let open = sheet(&harness);
        assert_eq!(open.draft.tags.ids, [label_id(1), label_id(2)]);
        let nameless = Label {
            label_id: label_id(2),
            name: None,
        };
        let last = ActiveFilter::IncludedTag(nameless);
        assert_eq!(open.chosen.last(), Some(&last));
        let out = FilterEdit::Tag(label_id(2), TagPick::Off);
        harness.screen.edit_filter(&out);
        assert_eq!(sheet(&harness).draft.tags.ids, [label_id(1)]);
    });
}

#[test]
fn a_change_of_user_with_the_sheet_closed_loads_only_the_list_that_names_a_chip() {
    run(async {
        let harness = open().await;
        with_tag(&harness).await;
        harness.scope.move_to(2, None);
        idle().await;
        let asked = [LabelKind::Tags, LabelKind::Authors, LabelKind::Tags];
        assert_eq!(harness.labels.asked(), asked);
        assert_eq!(chip(&harness).name.as_deref(), Some("Action"));
        assert_eq!(harness.server.pages(), [1, 1, 1], "the list restarted once");
    });
}

#[test]
fn a_list_asked_for_under_another_user_is_never_shown() {
    run(async {
        for told in [Told::Changes, Told::Nothing] {
            let harness = open_told(Query::default(), told);
            idle().await;
            harness.labels.slow(Duration::from_secs(5));
            harness.screen.open_filters();
            idle().await;
            harness.scope.move_to(2, Some(USER_B));
            let theirs = labels(Origin::Server, &[(7, "Theirs")]);
            harness.labels.answer(LabelKind::Tags, theirs);
            idle().await;
            let mut states = harness.screen.watch();
            for _ in 0..12 {
                pass(Duration::from_secs(1)).await;
                let state = states.borrow_and_update().clone();
                let seen = names(&state.sheet.expect("open").tags);
                assert!(seen.is_empty() || seen == ["Theirs"], "{seen:?}");
            }
            assert_eq!(names(&sheet(&harness).tags), ["Theirs"]);
        }
    });
}

#[test]
fn a_new_session_of_the_same_user_ends_with_the_lists() {
    run(async {
        let harness = open().await;
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        idle().await;
        harness.scope.move_to(2, None);
        harness.scope.move_to(3, Some(USER_A));
        pass(Duration::from_secs(3)).await;
        assert_eq!(names(&sheet(&harness).tags).len(), 3);
    });
}

#[test]
fn closing_the_screen_drops_the_lists_in_flight() {
    run(async {
        let harness = open().await;
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        idle().await;
        harness.screen.close();
        pass(Duration::from_secs(2)).await;
        assert_eq!(harness.labels.asked(), BOTH);
        assert!(harness.labels.answered().is_empty(), "the requests ended");
        assert_eq!(sheet(&harness).tags, Options::Loading);
    });
}

/// The server is found to answer again.
async fn reconnect(harness: &Harness) {
    harness.reach.turn(Reach::Unreachable);
    idle().await;
    harness.reach.turn(Reach::Reachable);
    idle().await;
}

#[test]
fn a_reconnect_asks_again_only_for_the_lists_that_ended_without_the_server() {
    run(async {
        let harness = open().await;
        let refused = Err(ContentError::Failed(ErrorCode::ServerError));
        harness.labels.answer(LabelKind::Tags, refused.clone());
        let saved = labels(Origin::Cache, &[(11, "Otomo")]);
        harness.labels.answer(LabelKind::Authors, saved);
        harness.screen.open_filters();
        idle().await;
        harness.labels.answer(LabelKind::Authors, refused);
        for _ in 0..3 {
            reconnect(&harness).await;
        }
        let asked = [LabelKind::Tags, LabelKind::Authors, LabelKind::Authors];
        assert_eq!(harness.labels.asked(), asked);
        assert_eq!(names(&sheet(&harness).authors), ["Otomo"]);
    });
}

#[test]
fn a_list_that_ends_without_the_server_after_a_reconnect_is_asked_for_again() {
    run(async {
        let harness = open().await;
        let missing = || Err(ContentError::Offline);
        harness.labels.answer(LabelKind::Tags, missing());
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        reconnect(&harness).await;
        let found = labels(Origin::Server, &[(1, "Action")]);
        harness.labels.answer(LabelKind::Tags, found);
        pass(Duration::from_secs(3)).await;
        pass(Duration::from_secs(3)).await;
        assert_eq!(names(&sheet(&harness).tags), ["Action"]);
        let asked = [LabelKind::Tags, LabelKind::Authors, LabelKind::Tags];
        assert_eq!(harness.labels.asked(), asked);
    });
}

#[test]
fn a_reconnect_with_the_sheet_closed_leaves_the_lists_for_its_next_opening() {
    run(async {
        let harness = open().await;
        harness
            .labels
            .answer(LabelKind::Tags, Err(ContentError::Offline));
        harness.screen.open_filters();
        idle().await;
        harness.screen.cancel_filters();
        reconnect(&harness).await;
        assert_eq!(harness.labels.asked(), BOTH);
        harness.screen.open_filters();
        idle().await;
        let asked = [LabelKind::Tags, LabelKind::Authors, LabelKind::Tags];
        assert_eq!(harness.labels.asked(), asked);
    });
}

#[test]
fn the_revision_moves_with_the_lists_and_not_with_the_draft() {
    run(async {
        let harness = open().await;
        let revision = || sheet(&harness).options_revision;
        harness.labels.slow(Duration::from_secs(1));
        harness.screen.open_filters();
        let loading = revision();
        pass(Duration::from_secs(2)).await;
        let ready = revision();
        assert!(ready > loading, "the lists came");
        harness.screen.edit_filter(&include(1));
        harness.screen.search("book 4");
        harness.screen.cancel_filters();
        harness.screen.open_filters();
        assert_eq!(revision(), ready, "the same lists");
        harness.scope.move_to(2, Some(USER_B));
        idle().await;
        let dropped = revision();
        assert!(dropped > ready, "the lists of the old user are gone");
        pass(Duration::from_secs(2)).await;
        assert!(revision() > dropped);
    });
}
