//! `USER-C3`, `USER-O1`, `USER-C13`: who the page shows, from the cache, the server or neither.

use std::sync::Arc;
use std::time::Duration;

use gatuno_http::Reachability;
use gatuno_profile::domain::{Editing, Failure, Identity, ImageLimits, UploadStatus};
use gatuno_store::Database;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{FakeSecretStore, HttpMock, RefusedPort};

use super::rig::{
    ANA, BRUNO, NEW, OLD, Rig, fetched, fetches, held, known, profile, quiet, real, serve_me,
    serve_me_now, server, showing_ana, shows, store,
};

/// A device that has shown Ana before.
async fn seen() -> Arc<Database> {
    let api = server().await;
    let database = store();
    let first = started(&api.uri(), &database);
    shows(&first.profile.open(), &known(ANA, OLD)).await;
    database
}

/// A start with Ana signed in.
fn started(server: &str, database: &Arc<Database>) -> Rig {
    Rig::over(
        server,
        database,
        (Some(ANA), Arc::new(FakeSecretStore::new())),
    )
}

#[test]
fn the_first_state_is_the_cached_profile_and_the_refresh_follows() {
    real(async {
        let database = seen().await;
        let api = HttpMock::start().await;
        let (answer, mut hold) = held(profile(ANA, NEW));
        serve_me(&api, ANA, answer).await;
        let screen = started(&api.uri(), &database).profile.open();
        assert_eq!(screen.state().identity, known(ANA, OLD));
        hold.arrived().await;
        assert_eq!(screen.state().identity, known(ANA, OLD));
        hold.open();
        shows(&screen, &known(ANA, NEW)).await;
    });
}

#[test]
fn a_page_opened_later_refreshes_again() {
    real(async {
        let api = server().await;
        // Both requests of the first page are answered with the old profile: only a request of
        // the second one can bring the new one.
        let (rig, first) = showing_ana(&api).await;
        drop(first);
        serve_me_now(&api, ANA, profile(ANA, NEW)).await;
        shows(&rig.profile.open(), &known(ANA, NEW)).await;
        assert_eq!(fetches(&api).await, 3);
    });
}

/// It does not join: the answer in flight can be older than the page.
#[test]
fn a_page_opened_during_a_refresh_sends_its_own() {
    real(async {
        let api = HttpMock::start().await;
        let (answer, mut hold) = held(profile(ANA, OLD));
        serve_me(&api, ANA, answer).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let first = rig.profile.open();
        hold.arrived().await;
        let second = rig.profile.open();
        hold.open();
        shows(&first, &known(ANA, OLD)).await;
        shows(&second, &known(ANA, OLD)).await;
        // The one of the sign-in and one for each page.
        fetched(&api, 3).await;
        quiet().await;
        assert_eq!(fetches(&api).await, 3);
    });
}

#[test]
fn with_nothing_cached_the_state_is_loading_until_the_answer() {
    real(async {
        let api = HttpMock::start().await;
        let (answer, mut hold) = held(profile(ANA, OLD));
        serve_me(&api, ANA, answer).await;
        let screen = Rig::on(&api.uri(), Some(ANA)).profile.open();
        assert_eq!(screen.state().identity, Identity::Loading);
        hold.arrived().await;
        assert_eq!(screen.state().identity, Identity::Loading);
        hold.open();
        shows(&screen, &known(ANA, OLD)).await;
    });
}

#[test]
fn a_failed_refresh_keeps_the_cached_profile() {
    real(async {
        let database = seen().await;
        let api = HttpMock::start().await;
        serve_me(&api, ANA, ResponseTemplate::new(500)).await;
        let rig = started(&api.uri(), &database);
        let screen = rig.profile.open();
        fetched(&api, 2).await;
        quiet().await;
        assert_eq!(screen.state().identity, known(ANA, OLD));
        assert_eq!(screen.state().failure, None::<Failure>);
    });
}

#[test]
fn offline_the_cached_profile_shows() {
    real(async {
        let database = seen().await;
        let port = RefusedPort::bind().expect("port");
        let screen = started(&port.uri(), &database).profile.open();
        assert_eq!(screen.state().identity, known(ANA, OLD));
        quiet().await;
        assert_eq!(screen.state().identity, known(ANA, OLD));
    });
}

#[test]
fn a_first_start_offline_ends_unnamed_and_the_server_coming_back_fills_it() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let rig = Rig::on(&port.uri(), Some(ANA));
        let screen = rig.profile.open();
        let state = shows(&screen, &Identity::Unnamed).await;
        assert_eq!(state.editing, Editing::Available);
        let back = HttpMock::start_on(port).await.expect("the port listens");
        serve_me(&back, ANA, profile(ANA, OLD)).await;
        rig.http.set_reachability(Reachability::Unreachable);
        rig.http.set_reachability(Reachability::Reachable);
        shows(&screen, &known(ANA, OLD)).await;
    });
}

#[test]
fn a_refresh_the_server_answered_is_not_repeated_on_a_reconnect() {
    real(async {
        let api = server().await;
        let (rig, _screen) = showing_ana(&api).await;
        let before = fetches(&api).await;
        rig.http.set_reachability(Reachability::Unreachable);
        quiet().await;
        rig.http.set_reachability(Reachability::Reachable);
        quiet().await;
        assert_eq!(fetches(&api).await, before);
    });
}

#[test]
fn a_guest_cannot_edit() {
    real(async {
        let api = server().await;
        let screen = Rig::on(&api.uri(), None).profile.open();
        quiet().await;
        let state = screen.state();
        assert_eq!(state.identity, Identity::Guest);
        assert_eq!(state.editing, Editing::Unavailable);
        assert_eq!(fetches(&api).await, 0);
    });
}

#[test]
fn the_limits_of_a_picked_image_are_in_the_state() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let state = Rig::on(&port.uri(), Some(ANA)).profile.open().state();
        let limits = |max_width| ImageLimits {
            max_width,
            jpeg_quality: 85,
        };
        let seen = (state.avatar_limits, state.banner_limits);
        assert_eq!(seen, (limits(1024), limits(2048)));
        assert_eq!(state.avatar_upload, UploadStatus::Idle);
    });
}

#[test]
fn after_a_change_of_user_nothing_of_the_first_shows() {
    real(async {
        let api = HttpMock::start().await;
        serve_me(&api, ANA, profile(ANA, OLD)).await;
        let (answer, mut hold) = held(profile(BRUNO, OLD));
        serve_me(&api, BRUNO, answer).await;
        let (rig, screen) = showing_ana(&api).await;
        rig.sign_in(BRUNO);
        // Read at once, before any task has seen the change.
        assert_eq!(screen.state().identity, Identity::Loading);
        assert_eq!(screen.watch().borrow().identity, Identity::Loading);
        hold.arrived().await;
        assert_eq!(screen.state().identity, Identity::Loading);
        hold.open();
        shows(&screen, &known(BRUNO, OLD)).await;
    });
}

#[test]
fn an_answer_for_the_first_user_is_dropped_after_a_change() {
    real(async {
        let api = HttpMock::start().await;
        let (answer, mut hold) = held(profile(ANA, OLD));
        serve_me(&api, ANA, answer).await;
        serve_me(&api, BRUNO, ResponseTemplate::new(500)).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let screen = rig.profile.open();
        hold.arrived().await;
        rig.sign_in(BRUNO);
        hold.open();
        shows(&screen, &Identity::Unnamed).await;
        quiet().await;
        assert_eq!(screen.state().identity, Identity::Unnamed);
    });
}

#[test]
fn a_sign_out_shows_the_guest_at_once_and_on_the_stream() {
    real(async {
        let api = server().await;
        let (rig, screen) = showing_ana(&api).await;
        let mut states = screen.watch();
        rig.sign_out();
        let told = tokio::time::timeout(
            super::rig::LIMIT,
            states.wait_for(|state| state.identity == Identity::Guest),
        );
        assert_eq!(
            told.await.expect("told").expect("alive").editing,
            Editing::Unavailable
        );
        assert_eq!(screen.state().identity, Identity::Guest);
    });
}

#[test]
fn the_same_user_starts_from_loading_after_a_new_sign_in() {
    real(async {
        let api = HttpMock::start().await;
        serve_me(&api, ANA, ResponseTemplate::new(500)).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let screen = rig.profile.open();
        shows(&screen, &Identity::Unnamed).await;
        rig.sign_out();
        quiet().await;
        let (answer, mut hold) = held(profile(ANA, OLD));
        serve_me_now(&api, ANA, answer).await;
        rig.sign_in(ANA);
        hold.arrived().await;
        assert_eq!(screen.state().identity, Identity::Loading);
        hold.open();
        shows(&screen, &known(ANA, OLD)).await;
    });
}

#[test]
fn a_profile_that_changes_elsewhere_reaches_the_stream() {
    real(async {
        let api = server().await;
        let (rig, screen) = showing_ana(&api).await;
        let mut states = screen.watch();
        serve_me_now(&api, ANA, profile(ANA, NEW)).await;
        rig.account.refresh().await.expect("refreshed");
        let told = states.wait_for(|state| state.identity == known(ANA, NEW));
        let told = tokio::time::timeout(super::rig::LIMIT, told).await;
        assert!(told.expect("told").is_ok());
    });
}

async fn reconnect(rig: &Rig, times: usize) {
    for _ in 0..times {
        rig.http.set_reachability(Reachability::Unreachable);
        quiet().await;
        rig.http.set_reachability(Reachability::Reachable);
        quiet().await;
    }
}

/// How many profile requests a page sends that shows nothing for `answer`, and how many it has
/// sent after the server went away and came back several times.
async fn over_reconnections(answer: ResponseTemplate) -> (usize, usize) {
    let api = HttpMock::start().await;
    serve_me(&api, ANA, answer).await;
    let rig = Rig::on(&api.uri(), Some(ANA));
    let screen = rig.profile.open();
    shows(&screen, &Identity::Unnamed).await;
    fetched(&api, 2).await;
    let before = fetches(&api).await;
    reconnect(&rig, 4).await;
    (before, fetches(&api).await)
}

#[test]
fn a_refresh_that_times_out_is_not_sent_again_by_the_reconnections_it_causes() {
    // Longer than the receive timeout of the client.
    let slow = profile(ANA, OLD).set_delay(Duration::from_secs(10));
    assert_eq!(real(over_reconnections(slow)), (2, 2));
}

#[test]
fn a_refresh_the_server_fails_is_not_sent_again_on_a_reconnection() {
    let broken = ResponseTemplate::new(500);
    assert_eq!(real(over_reconnections(broken)), (2, 2));
    let malformed = ResponseTemplate::new(200).set_body_string("not json");
    assert_eq!(real(over_reconnections(malformed)), (2, 2));
}
