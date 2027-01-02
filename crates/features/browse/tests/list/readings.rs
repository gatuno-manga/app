//! What the cards say of the reading (#954): asked for all the books at once, again after a save,
//! and never shown to another user.

use gatuno_browse::domain::{Load, State};
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{Reading, Save, Target, UserKey};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, recorded_first, recorded_with};
use serde_json::{Value, json};

use crate::common::{USER_A, USER_B, book_id, idle, open, run};
use crate::rig::{Rig, real, until};

const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";

fn chapter(number: f64) -> Reading {
    Reading::Chapter {
        number,
        total: None,
    }
}

fn reading(state: &State, number: u32) -> Option<Reading> {
    state.readings.get(&book_id(number)).copied()
}

#[test]
fn the_books_of_each_page_are_asked_for_all_at_once() {
    run(async {
        let harness = open().await;
        let first = harness.marks.reads();
        assert_eq!(first.len(), 1, "one read for a page, not one per card");
        assert_eq!(first[0].1.len(), 20);

        harness.screen.load_more();
        idle().await;

        let reads = harness.marks.reads();
        assert_eq!(reads.len(), 2);
        assert_eq!(reads[1].1.len(), 40);
    });
}

#[test]
fn a_save_changes_the_card_and_asks_for_no_page() {
    run(async {
        let harness = open().await;
        assert_eq!(reading(&harness.screen.state(), 45), None);

        harness.marks.keep(USER_A, (45, 7.0));
        harness.marks.save();
        idle().await;

        let state = harness.screen.state();
        assert_eq!(reading(&state, 45), Some(chapter(7.0)));
        assert_eq!(state.readings.len(), 1, "the other cards say nothing");
        assert_eq!(harness.server.pages(), [1]);
    });
}

#[test]
fn a_save_that_changes_no_card_wakes_nobody() {
    run(async {
        let harness = open().await;
        let mut states = harness.screen.watch();
        states.mark_unchanged();

        harness.marks.save();
        idle().await;

        assert_eq!(harness.marks.reads().len(), 2, "it did look");
        assert!(!states.has_changed().expect("open"));
    });
}

#[test]
fn a_refresh_keeps_what_the_cards_say_while_it_loads() {
    run(async {
        let harness = open().await;
        harness.marks.keep(USER_A, (45, 7.0));
        harness.marks.save();
        idle().await;

        harness.screen.refresh();

        let state = harness.screen.state();
        assert_eq!(state.load, Load::Refreshing);
        assert_eq!(reading(&state, 45), Some(chapter(7.0)));
    });
}

#[test]
fn another_user_never_sees_what_was_asked_for_the_one_before() {
    run(async {
        let harness = open().await;
        harness.marks.keep(USER_A, (45, 7.0));
        harness.marks.save();
        idle().await;
        harness.marks.hold.forget_permits(1000);
        harness.marks.save();
        idle().await;

        harness.scope.move_to(2, Some(USER_B));
        idle().await;
        assert!(
            harness.screen.state().readings.is_empty(),
            "gone with the books"
        );
        harness.marks.hold.add_permits(1000);
        idle().await;

        assert!(harness.screen.state().readings.is_empty());
        let last = harness.marks.reads().pop().expect("a read");
        assert_eq!(
            last.0,
            UserKey::User(gatuno_core::UserId::new(USER_B).expect("user"))
        );
    });
}

#[test]
fn an_answer_for_the_one_before_is_dropped_before_the_screen_hears_of_the_change() {
    run(async {
        let harness = crate::common::open_told(
            gatuno_browse::domain::Query::default(),
            crate::common::Told::Nothing,
        );
        idle().await;
        harness.marks.keep(USER_A, (45, 7.0));
        harness.marks.hold.forget_permits(1000);
        harness.marks.save();
        idle().await;

        harness.scope.move_to(2, Some(USER_B));
        harness.marks.hold.add_permits(1000);
        idle().await;

        assert_eq!(reading(&harness.screen.state(), 45), None);
    });
}

/// `GET /books` for a signed-in reader: one book, at chapter `index` of 5.
async fn serve_reader(api: &HttpMock) {
    let book: Value = recorded_first(
        "books-user",
        &json!({
            "id": book_id(1).as_str(), "title": "Read", "totalChapters": 5,
            "chaptersPerLanguage": [{"language": "en", "count": 5}],
            "readingProgress": {"chaptersRead": 1, "lastChapter":
                {"id": CHAPTER, "title": "Chapter", "index": 2, "languageCode": "en"}},
        }),
    )
    .expect("recorded");
    let page = recorded_with(
        "books",
        &json!({"data": [book], "metadata": {"total": 1, "page": 1, "lastPage": 1}}),
    )
    .expect("recorded");
    Mock::given(method("GET"))
        .and(path("/books"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page))
        .mount(api.server())
        .await;
}

fn save(rig: &Rig, book: BookId) {
    let save = Save {
        target: Target {
            book,
            chapter: ChapterId::new("c0000000-0000-4000-8000-000000000002").expect("id"),
            kind: gatuno_content::ChapterKind::Image,
            total_pages: Some(5),
        },
        page: 1,
        furthest: 1,
    };
    rig.progress
        .save(&rig.progress.scope(), &save)
        .expect("saved");
}

#[test]
fn the_list_of_the_server_and_a_save_over_it_are_what_the_card_says() {
    real(async {
        let api = HttpMock::start().await;
        serve_reader(&api).await;
        let rig = Rig::on(&api.uri());
        rig.sign_in(USER_A, &[]);
        let screen = rig.browse.open(gatuno_browse::domain::Opening::default());

        let said = Reading::Chapter {
            number: 2.0,
            total: Some(5),
        };
        until(&screen, |state| reading(state, 1) == Some(said)).await;

        // A chapter this device never saw has no number: the card says nothing until it does.
        save(&rig, book_id(1));
        until(&screen, |state| state.readings.is_empty()).await;

        rig.sign_out();
        until(&screen, |state| {
            state.readings.is_empty() && matches!(state.load, Load::Ready(_))
        })
        .await;
    });
}

#[test]
fn a_refresh_that_brings_the_same_books_asks_for_the_readings_again() {
    run(async {
        let harness = open().await;
        harness.marks.keep(USER_A, (45, 7.0));

        harness.screen.refresh();
        idle().await;

        assert_eq!(reading(&harness.screen.state(), 45), Some(chapter(7.0)));
    });
}
