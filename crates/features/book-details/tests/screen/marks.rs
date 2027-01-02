//! When a chapter shows as read (`BOOK-C15`, `BOOK-C25`): its progress says so, a mark of this
//! device says so and no later list took it back, or the list of the server says so.

use std::time::Duration;

use gatuno_book_details::domain::{Details, Reading, Source};
use gatuno_core::ServerAddress;
use gatuno_session::{Credentials, Token};

use super::common::{
    Rig, akira, details_where, list_requests, loaded, reads, rig, rig_signed_in, run, same, save,
};
use Reading::{Completed, Read, Started, Unread};

const NOW: Duration = Duration::ZERO;
const READ: Option<bool> = Some(true);
const UNREAD: Option<bool> = Some(false);
/// What the api sends to a guest, or to a user whose token it did not take.
const SILENT: Option<bool> = None;

/// A second user, in an access token that expires far ahead.
const BRUNO: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

fn readings(details: &Details) -> Vec<Reading> {
    details.chapters.iter().map(|each| each.reading).collect()
}

/// What a new screen of the book shows.
async fn opened(rig: &Rig) -> Vec<Reading> {
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    screen.close();
    readings(&details)
}

/// What a new screen shows when the list says `says`.
async fn listed(rig: &Rig, says: &[Option<bool>]) -> Vec<Reading> {
    rig.lists_read(says, NOW).await;
    opened(rig).await
}

async fn the_list_is_asked_for(rig: &Rig) {
    while list_requests(&rig.api).await == 0 {
        tokio::task::yield_now().await;
    }
}

#[test]
fn a_chapter_the_server_has_marked_is_read_and_opens_at_the_top() {
    run(async {
        let rig = rig_signed_in().await;
        rig.lists_read(&[READ, UNREAD], NOW).await;
        let details = loaded(&rig.details.open(akira())).await;
        same(readings(&details), vec![Read { page: 0 }, Unread]);
        same(details.chapters.first().map(|each| each.open_at), Some(0));
    });
}

#[test]
fn a_mark_that_waits_to_be_sent_is_read_whatever_the_list_says() {
    run(async {
        let rig = rig_signed_in().await;
        (1..=3).for_each(|number| rig.mark(number));
        let all = vec![Read { page: 0 }; 3];
        same(listed(&rig, &[UNREAD, UNREAD, READ]).await, all.clone());
        same(listed(&rig, &[SILENT; 3]).await, all);
        let waiting = rig
            .progress
            .unsynced_read_marks(rig.progress.scope().user());
        same(waiting.expect("marks").len(), 3);
    });
}

#[test]
fn a_mark_that_was_sent_gives_way_to_the_next_list_that_says_unread() {
    run(async {
        let rig = rig_signed_in().await;
        (1..=3).for_each(|number| rig.mark(number));
        rig.marks_are_sent();
        // A list that does not say it takes no mark back.
        same(listed(&rig, &[SILENT; 3]).await, vec![Read { page: 0 }; 3]);
        let shown = listed(&rig, &[UNREAD, READ, READ]).await;
        same(shown, vec![Unread, Read { page: 0 }, Read { page: 0 }]);
        // Unmarked on the website after the list that had it marked.
        let shown = listed(&rig, &[UNREAD, READ, UNREAD]).await;
        same(shown, vec![Unread, Read { page: 0 }, Unread]);
        let rig = rig.offline_signed_in();
        same(opened(&rig).await, vec![Unread, Read { page: 0 }, Unread]);
    });
}

#[test]
fn a_mark_sent_while_the_screen_is_open_stays_read() {
    run(async {
        let rig = rig_signed_in().await;
        rig.lists_read(&[UNREAD, UNREAD], NOW).await;
        let screen = rig.details.open(akira());
        same(readings(&loaded(&screen).await), vec![Unread, Unread]);
        rig.mark(1);
        details_where(&screen, reads(0, Read { page: 0 })).await;
        rig.marks_are_sent();
        // Another change has the screen joined again, over the list of before the mark.
        save(&rig, 2, (1, 10));
        let after = details_where(&screen, reads(1, Started { page: 1 })).await;
        same(
            readings(&after),
            vec![Read { page: 0 }, Started { page: 1 }],
        );
    });
}

#[test]
fn a_mark_sent_after_the_list_was_asked_for_does_not_give_way_to_it() {
    run(async {
        let rig = rig_signed_in().await;
        rig.lists_read(&[UNREAD], Duration::from_millis(300)).await;
        rig.mark(1);
        let screen = rig.details.open(akira());
        the_list_is_asked_for(&rig).await;
        rig.marks_are_sent();
        same(readings(&loaded(&screen).await), vec![Read { page: 0 }]);
        // The next one was asked for after it was sent.
        same(listed(&rig, &[UNREAD]).await, vec![Unread]);
    });
}

#[test]
fn a_mark_that_was_sent_does_not_give_way_to_the_saved_list() {
    run(async {
        let rig = rig_signed_in().await;
        same(listed(&rig, &[UNREAD]).await, vec![Unread]);
        rig.mark(1);
        rig.marks_are_sent();
        let rig = rig.offline_signed_in();
        same(opened(&rig).await, vec![Read { page: 0 }]);
    });
}

#[test]
fn progress_that_counts_as_read_stays_read_when_the_server_says_unread() {
    run(async {
        let rig = rig_signed_in().await;
        save(&rig, 1, (9, 10));
        save(&rig, 2, (8, 10));
        save(&rig, 3, (2, 10));
        let shown = listed(&rig, &[UNREAD; 3]).await;
        let expected = vec![Completed { page: 9 }, Read { page: 8 }, Started { page: 2 }];
        same(shown, expected);
    });
}

#[test]
fn a_chapter_marked_on_the_server_keeps_the_page_of_its_progress() {
    run(async {
        let rig = rig_signed_in().await;
        save(&rig, 1, (2, 10));
        save(&rig, 2, (9, 10));
        rig.lists_read(&[READ, READ], NOW).await;
        let details = loaded(&rig.details.open(akira())).await;
        let expected = vec![Read { page: 2 }, Completed { page: 9 }];
        same(readings(&details), expected);
        same(details.chapters.first().map(|each| each.open_at), Some(2));
    });
}

#[test]
fn offline_the_last_known_marks_show() {
    run(async {
        let rig = rig_signed_in().await;
        let expected = vec![Read { page: 0 }, Unread];
        same(listed(&rig, &[READ, UNREAD]).await, expected.clone());
        let rig = rig.offline_signed_in();
        let details = loaded(&rig.details.open(akira())).await;
        same(details.chapters_source, Some(Source::Cache));
        same(readings(&details), expected);
    });
}

#[test]
fn a_guest_has_the_marks_of_this_device_only() {
    run(async {
        let rig = rig().await;
        rig.mark(1);
        let expected = vec![Read { page: 0 }, Unread];
        same(listed(&rig, &[SILENT, SILENT]).await, expected);
    });
}

#[test]
fn the_marks_of_one_user_do_not_show_for_the_next() {
    run(async {
        let rig = rig_signed_in().await;
        same(listed(&rig, &[READ]).await, vec![Read { page: 0 }]);

        rig.session.detach().cleared().expect("cleared");
        same(listed(&rig, &[SILENT]).await, vec![Unread]);

        let server = ServerAddress::new(&rig.api.uri()).expect("address");
        let (access, refresh) = (Token::new(BRUNO), Token::new("refresh"));
        let bruno = Credentials::new(server.origin().clone(), access, refresh);
        rig.session.store_sign_in(bruno).expect("sign in");
        // Not known for this user, though the row of the other still says it.
        same(listed(&rig, &[SILENT]).await, vec![Unread]);

        let rig = rig.offline_signed_in();
        same(opened(&rig).await, vec![Read { page: 0 }]);
    });
}
