//! The launch intent (`BOOK-C10`): an input and a command, applied once by its nonce.

use gatuno_browse::domain::{
    FilterEdit, FocusRequest, Launch, LaunchFocus, Load, Opening, Pick, Sort,
};
use gatuno_content::{BookType, Order, OrderBy};

use crate::common::{Harness, Told, debounced, idle, load, open, open_with, run};

const fn intent(nonce: u64, sort: Option<Sort>) -> Launch {
    Launch {
        nonce,
        focus: Some(LaunchFocus::Search),
        sort,
    }
}

const fn request(nonce: u64) -> FocusRequest {
    FocusRequest {
        nonce,
        target: LaunchFocus::Search,
    }
}

async fn opened(launch: Launch, applied: Option<u64>) -> Harness {
    let opening = Opening {
        launch: Some(launch),
        applied,
        ..Opening::default()
    };
    let harness = open_with(opening, Told::Changes);
    idle().await;
    harness
}

#[test]
fn an_intent_of_the_opening_is_part_of_the_first_load() {
    run(async {
        let harness = opened(intent(7, Some(Sort::UpdatedNewest)), None).await;
        let state = harness.screen.state();
        assert_eq!(state.query.sort, Sort::UpdatedNewest);
        assert_eq!(state.focus, Some(request(7)));
        assert_eq!(state.applied_launch, Some(7));
        let asked: Vec<_> = harness.server.requests();
        assert_eq!(asked.len(), 1, "one load, already sorted");
        assert_eq!(
            asked.first().map(|query| (query.order_by, query.order)),
            Some((OrderBy::UpdatedAt, Order::Desc))
        );
        // A rotation draws the screen again and sends the same opening.
        harness.screen.focus_taken(7);
        harness.screen.sort(Sort::TitleAscending);
        harness.screen.launch(intent(7, Some(Sort::UpdatedNewest)));
        idle().await;
        let state = harness.screen.state();
        assert_eq!(
            (state.query.sort, state.focus),
            (Sort::TitleAscending, None)
        );
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn after_process_death_an_applied_intent_does_nothing_and_a_new_one_applies() {
    run(async {
        let first = opened(intent(7, Some(Sort::UpdatedNewest)), None).await;
        let saved = first.screen.state().applied_launch;
        drop(first);
        let again = opened(intent(7, Some(Sort::UpdatedNewest)), saved).await;
        let state = again.screen.state();
        assert_eq!((state.query.sort, state.focus), (Sort::AddedNewest, None));
        assert_eq!(state.applied_launch, Some(7), "still known to the next one");
        let newer = opened(intent(8, Some(Sort::UpdatedNewest)), saved).await;
        let state = newer.screen.state();
        assert_eq!(state.query.sort, Sort::UpdatedNewest);
        assert_eq!(state.focus, Some(request(8)));
    });
}

#[test]
fn an_intent_on_an_open_list_restarts_once_and_keeps_the_search_and_the_filter() {
    run(async {
        let harness = open().await;
        harness.screen.open_filters();
        let manga = FilterEdit::Type(BookType::Manga, Pick::Chosen);
        harness.screen.edit_filter(&manga);
        harness.screen.apply_filters();
        harness.screen.search("book 4");
        harness
            .screen
            .launch(intent(1, Some(Sort::PublishedOldest)));
        assert_eq!(load(&harness), Load::Loading);
        idle().await;
        debounced().await;
        let asked = harness.server.requests();
        let last = asked.last().expect("a request");
        assert_eq!(last.order_by, OrderBy::Publication);
        assert_eq!(last.search.as_deref(), Some("book 4"));
        assert_eq!(last.types, [BookType::Manga]);
        assert_eq!(
            asked.len(),
            2,
            "the filter was overtaken, the debounce taken over"
        );
    });
}

#[test]
fn two_equal_intents_with_their_own_nonces_are_both_applied() {
    run(async {
        let harness = open().await;
        for nonce in [1, 2] {
            harness
                .screen
                .launch(intent(nonce, Some(Sort::TitleAscending)));
            assert_eq!(harness.screen.state().query.sort, Sort::TitleAscending);
            assert_eq!(harness.screen.state().focus, Some(request(nonce)));
            harness.screen.focus_taken(nonce);
            assert_eq!(harness.screen.state().focus, None);
            harness.screen.sort(Sort::TitleDescending);
            idle().await;
        }
        assert_eq!(harness.screen.state().applied_launch, Some(2));
    });
}

#[test]
fn an_intent_without_a_part_leaves_that_part_alone() {
    run(async {
        let harness = open().await;
        harness.screen.launch(intent(1, None));
        idle().await;
        assert_eq!(harness.server.pages(), [1], "no sort, no reload");
        assert_eq!(harness.screen.state().books.len(), 20);
        let empty = Launch {
            nonce: 2,
            focus: None,
            sort: None,
        };
        harness.screen.launch(empty);
        let state = harness.screen.state();
        assert_eq!(state.focus, Some(request(1)), "the pending focus stays");
        assert_eq!(state.applied_launch, Some(2));
        let same = Launch {
            nonce: 3,
            focus: None,
            sort: Some(Sort::AddedNewest),
        };
        harness.screen.launch(same);
        idle().await;
        assert_eq!(harness.server.pages(), [1], "the sort was that one already");
    });
}

#[test]
fn taking_an_older_focus_leaves_a_newer_request() {
    run(async {
        let harness = open().await;
        harness.screen.launch(intent(1, None));
        harness.screen.launch(intent(2, None));
        harness.screen.focus_taken(1);
        assert_eq!(harness.screen.state().focus, Some(request(2)));
    });
}

#[test]
fn an_older_nonce_is_a_new_opening_because_only_the_last_one_is_compared() {
    run(async {
        let harness = open().await;
        for nonce in [7, 8, 7] {
            harness
                .screen
                .launch(intent(nonce, Some(Sort::TitleAscending)));
            let state = harness.screen.state();
            assert_eq!(state.query.sort, Sort::TitleAscending, "{nonce} applied");
            assert_eq!(state.focus, Some(request(nonce)));
            assert_eq!(state.applied_launch, Some(nonce));
            harness.screen.focus_taken(nonce);
            harness.screen.sort(Sort::TitleDescending);
            idle().await;
        }
        harness.screen.launch(intent(7, Some(Sort::TitleAscending)));
        assert_eq!(harness.screen.state().query.sort, Sort::TitleDescending);
    });
}

#[test]
fn an_opening_with_an_older_nonce_than_the_saved_one_applies() {
    run(async {
        // The counter of the caller can start again in a new process.
        let harness = opened(intent(1, Some(Sort::UpdatedNewest)), Some(8)).await;
        let state = harness.screen.state();
        assert_eq!(state.query.sort, Sort::UpdatedNewest);
        assert_eq!(state.applied_launch, Some(1));
    });
}
