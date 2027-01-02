//! What the cards say of the reading (`HOME-C21`, #954): asked for the books of all the sections
//! at once, again after a save, and never shown to another user.

#![expect(
    clippy::excessive_nesting,
    reason = "the body of a test is an async block, which already is one level"
)]

use gatuno_content::Origin;
use gatuno_core::{BookId, UserId};
use gatuno_home::domain::State;
use gatuno_progress::{Reading, UserKey};
use gatuno_testkit::{recorded_first, recorded_with};
use serde_json::{Value, json};

use super::common::{ADA, BOB, Kept, Rig, book, mount, run, serve_by_ids, server, until};
use super::scripted::{Controls, Untold, open, quiet, scripted};

fn user_key(text: &str) -> UserKey {
    UserKey::User(UserId::new(text).expect("id"))
}

fn chapter_of_twelve(number: f64) -> Reading {
    Reading::Chapter {
        number,
        total: Some(12),
    }
}

fn reading(state: &State, number: u32) -> Option<Reading> {
    state.readings.get(&book(number)).copied()
}

/// Lets the two lists and continue reading end once.
fn release(controls: &Controls) {
    controls.script.release(2);
    controls.recents.add_permits(1);
}

#[test]
fn the_books_of_all_the_sections_are_asked_for_at_once() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, Some(ADA));
        controls.marks.keep(&user_key(ADA), (1, 4.0));
        let screen = open(&ports);
        release(&controls);

        until(&screen, |state| {
            reading(state, 1) == Some(chapter_of_twelve(4.0))
        })
        .await;
        quiet().await;

        // The lists answer the books 1 and 2, and continue reading the book 1.
        let (_, books) = controls.marks.reads().pop().expect("a read");
        let mut ids: Vec<BookId> = books;
        ids.sort_by(|one, other| one.as_str().cmp(other.as_str()));
        assert_eq!(ids, [book(1), book(2)], "each once, all together");
        assert!(controls.marks.reads().len() <= 3, "one per publication");
    });
}

#[test]
fn a_save_changes_the_card_and_loads_no_list() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, None);
        let screen = open(&ports);
        release(&controls);
        until(&screen, |state| !state.latest_updates.books.is_empty()).await;
        quiet().await;
        let loads = controls.script.started();

        controls.marks.keep(&UserKey::Guest, (1, 3.0));
        controls.marks.save();

        until(&screen, |state| {
            reading(state, 1) == Some(chapter_of_twelve(3.0))
        })
        .await;
        assert_eq!(controls.script.started(), loads);
    });
}

#[test]
fn a_save_that_changes_no_card_wakes_nobody() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, None);
        let screen = open(&ports);
        release(&controls);
        until(&screen, |state| !state.latest_updates.books.is_empty()).await;
        quiet().await;
        let reads = controls.marks.reads().len();
        let mut states = screen.watch();
        states.mark_unchanged();

        controls.marks.save();
        quiet().await;

        assert_eq!(controls.marks.reads().len(), reads + 1, "it did look");
        assert!(!states.has_changed().expect("open"));
    });
}

#[test]
fn a_change_of_user_takes_the_readings_of_the_one_before_at_once() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, Some(ADA));
        controls.marks.keep(&user_key(ADA), (1, 4.0));
        let screen = open(&ports);
        release(&controls);
        // Continue reading can end first, so the lists are waited for too.
        until(&screen, |state| {
            !state.latest_updates.books.is_empty()
                && reading(state, 1) == Some(chapter_of_twelve(4.0))
        })
        .await;

        // The loads of the new user are held, so only the reset can have changed the state.
        controls.who.set(user_key(BOB));

        until(&screen, |state| state.latest_updates.books.is_empty()).await;
        assert!(screen.state().readings.is_empty());
    });
}

#[test]
fn an_answer_for_the_one_before_is_dropped_before_the_screen_hears_of_the_change() {
    run(async {
        let (mut ports, controls) = scripted(Origin::Server, Some(ADA));
        let now = super::scripted::Knob::new(user_key(ADA));
        ports.accounts = std::sync::Arc::new(Untold {
            now: now.clone(),
            told: super::scripted::Knob::new(user_key(ADA)),
        });
        controls.marks.keep(&user_key(ADA), (1, 4.0));
        controls.marks.hold.forget_permits(1000);
        let screen = open(&ports);
        release(&controls);
        quiet().await;
        assert!(!controls.marks.reads().is_empty(), "a read is held");

        now.set(user_key(BOB));
        // Only the held read ends: a later one, for the new user, must not cover what it wrote.
        controls.marks.hold.add_permits(1);
        quiet().await;

        assert!(screen.state().readings.is_empty());
    });
}

/// A list item of the server for a signed-in reader, at chapter `index` of 12.
fn listed(number: u32, index: u32) -> Value {
    recorded_first(
        "books-user",
        &json!({
            "id": book(number).as_str(), "title": format!("Book {number}"), "totalChapters": 12,
            "chaptersPerLanguage": [{"language": "en", "count": 12}],
            "readingProgress": {"chaptersRead": 1, "lastChapter": {
                "id": "c0000000-0000-4000-8000-000000000009", "title": "Chapter",
                "index": index, "languageCode": "en"}},
        }),
    )
    .expect("recorded")
}

#[test]
fn the_list_of_the_server_is_what_the_cards_say_and_a_guest_sees_none_of_it() {
    run(async {
        let api = server().await;
        let books = [listed(1, 7)];
        let page = recorded_with(
            "books",
            &json!({"data": books, "metadata": {"total": 1, "page": 1, "lastPage": 1}}),
        )
        .expect("recorded");
        let answer = gatuno_testkit::wiremock::ResponseTemplate::new(200).set_body_json(page);
        serve_by_ids(&api, &books).await;
        mount(&api, "/books", answer).await;
        let rig = Rig::over(
            &api.uri(),
            &Kept::new(gatuno_preferences::SensitiveContent::Shown),
        );
        rig.sign_in(ADA);
        let screen = rig.home.open();

        until(&screen, |state| {
            reading(state, 1) == Some(chapter_of_twelve(7.0))
        })
        .await;
        rig.sign_out();

        until(&screen, |state| state.readings.is_empty()).await;
    });
}

/// The answer of the server can say more of how far the reader is and have the same books.
#[test]
fn a_load_that_brings_the_same_books_asks_for_the_readings_again() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, Some(ADA));
        let screen = open(&ports);
        release(&controls);
        until(&screen, |state| !state.continue_reading.books.is_empty()).await;
        quiet().await;

        // Only continue reading ends: it finds the book it had.
        controls.marks.keep(&user_key(ADA), (1, 5.0));
        screen.reload();
        controls.recents.add_permits(1);

        until(&screen, |state| {
            reading(state, 1) == Some(chapter_of_twelve(5.0))
        })
        .await;
    });
}

#[test]
fn continue_reading_says_the_reading_while_the_lists_still_load() {
    run(async {
        let (ports, controls) = scripted(Origin::Server, Some(ADA));
        controls.marks.keep(&user_key(ADA), (1, 4.0));
        let screen = open(&ports);

        controls.recents.add_permits(1);

        until(&screen, |state| {
            reading(state, 1) == Some(chapter_of_twelve(4.0))
        })
        .await;
        assert!(screen.state().latest_updates.books.is_empty());
    });
}
