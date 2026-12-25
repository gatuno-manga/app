//! Refresh, the sensitive-content value, the session scope and the close.

use std::time::Duration;

use gatuno_browse::domain::{Load, More};
use gatuno_content::SensitiveContent;

use gatuno_browse::domain::Query;

use crate::common::{Told, USER_B, idle, load, open, pass, run};

#[test]
fn refresh_reloads_from_page_one_and_keeps_the_books_until_the_answer() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        harness.server.slow_for("", Duration::from_secs(5));
        harness.screen.refresh();
        let state = harness.screen.state();
        assert_eq!(state.load, Load::Refreshing);
        assert_eq!(state.books.len(), 40);
        pass(Duration::from_secs(6)).await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 20);
        assert_eq!(state.load, Load::Ready(More::Available));
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

#[test]
fn a_change_of_the_sensitive_content_value_empties_the_list_and_reloads_from_page_one() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        harness.server.slow_for("", Duration::from_secs(5));
        harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden)
            .expect("value");
        idle().await;
        assert!(
            harness.screen.state().books.is_empty(),
            "the books go at once"
        );
        pass(Duration::from_secs(6)).await;
        assert_eq!(harness.screen.state().books.len(), 20);
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

#[test]
fn the_reload_asks_under_the_rule_of_content_and_the_screen_sends_no_filter_of_its_own() {
    run(async {
        let harness = open().await;
        let filter = |harness: &crate::common::Harness| {
            let asked = harness.server.requests();
            asked.last().map(|query| query.sensitive_content.clone())
        };
        assert_eq!(filter(&harness), Some(Vec::new()));
        harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden)
            .expect("value");
        idle().await;
        assert_eq!(filter(&harness), Some(vec!["Safe".to_owned()]));
        harness
            .settings
            .set_sensitive_content(SensitiveContent::Shown)
            .expect("value");
        idle().await;
        assert_eq!(filter(&harness), Some(Vec::new()));
    });
}

#[test]
fn a_sign_out_empties_the_list_and_loads_it_again_for_the_new_scope() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        harness.server.slow_for("", Duration::from_secs(5));
        harness.scope.move_to(2, None);
        idle().await;
        let state = harness.screen.state();
        assert!(state.books.is_empty(), "nothing of the old user stays");
        assert_eq!(state.load, Load::Loading);
        pass(Duration::from_secs(6)).await;
        assert_eq!(harness.screen.state().books.len(), 20);
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

#[test]
fn an_answer_fetched_under_another_user_is_never_shown() {
    run(async {
        let harness = crate::common::open_on(Query::default());
        harness.server.slow_for("", Duration::from_secs(5));
        idle().await;
        harness.scope.move_to(3, Some(USER_B));
        idle().await;
        assert!(harness.screen.state().books.is_empty());
        pass(Duration::from_secs(10)).await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 20, "loaded again for the new scope");
        assert_eq!(state.load, Load::Ready(More::Available));
    });
}

#[test]
fn an_answer_is_dropped_by_its_own_check_when_no_watcher_told_the_change() {
    run(async {
        let harness = crate::common::open_told(Query::default(), Told::Nothing);
        harness.server.slow_for("", Duration::from_secs(5));
        idle().await;
        harness.scope.move_to(2, Some(USER_B));
        pass(Duration::from_secs(6)).await;
        let state = harness.screen.state();
        assert!(state.books.is_empty(), "the answer was for the other user");
        assert_eq!(state.load, Load::Loading);
        assert_eq!(harness.server.pages(), [1, 1]);
        pass(Duration::from_secs(6)).await;
        assert_eq!(harness.screen.state().books.len(), 20);
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn a_page_of_the_new_user_is_not_appended_to_the_books_of_the_old_one() {
    run(async {
        let harness = crate::common::open_told(Query::default(), Told::Nothing);
        idle().await;
        harness.scope.move_to(2, None);
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2, 1], "started again");
        assert_eq!(harness.screen.state().books.len(), 20);
    });
}

#[test]
fn closing_ends_the_watches_and_drops_the_request_in_flight() {
    run(async {
        let harness = crate::common::open_on(Query::default());
        harness.server.slow_for("", Duration::from_secs(5));
        idle().await;
        harness.screen.close();
        pass(Duration::from_secs(10)).await;
        assert_eq!(load(&harness), Load::Loading, "the answer was dropped");
        harness.screen.refresh();
        harness.screen.search("x");
        harness.scope.move_to(9, None);
        harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden)
            .expect("value");
        pass(Duration::from_secs(10)).await;
        assert_eq!(
            harness.server.pages(),
            [1],
            "nothing was asked after the close"
        );
        assert!(harness.screen.state().query.search.is_empty());
    });
}
