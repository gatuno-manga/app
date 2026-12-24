//! `READ-O2`, `READ-O3` and `READ-O4`: the offline state, Retry and the reload on reconnect.

use std::net::TcpListener;
use std::time::Duration;

use gatuno_http::Reachability;
use gatuno_reader::application::Screen;
use gatuno_reader::domain::{Loaded, Offline, Source, State as Shown};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;

use super::common::{
    Rig, alive_tasks, chapter, dead_address, image_chapter, rig, run, serve, serve_page, settled,
    tasks_back_to,
};

/// The route the server answers a chapter on.
fn route(number: u32) -> String {
    format!("/chapters/{}", chapter(number).as_str())
}

/// The server at the address the client holds, started after the client was built.
async fn server_back(port: u16, number: u32) -> HttpMock {
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port is free again");
    let back = HttpMock::start_on(listener).await;
    let body = image_chapter(number, 2);
    serve(
        &back,
        &route(number),
        ResponseTemplate::new(200).set_body_json(&body),
    )
    .await;
    for position in 0..2 {
        serve_page(&back, &format!("{number}-{position}.png")).await;
    }
    back
}

/// A device whose server does not answer, and the port it will answer on.
async fn down() -> (Rig, u16) {
    let (port, address) = dead_address();
    (rig().await.offline_at(&address), port)
}

/// The offline state after `tries` failed tries of Retry.
fn after(tries: u32) -> Shown {
    Shown::Offline(Offline {
        still_offline: tries,
    })
}

/// The Retry command, and the state it leads to.
async fn retried_to(screen: &Screen, wanted: Shown) {
    screen.retry();
    until(screen, |state| *state == wanted).await;
}

/// The opened chapter of a state.
fn opened(state: Shown) -> Loaded {
    match state {
        Shown::Loaded(found) => found,
        other => panic!("not loaded: {other:?}"),
    }
}

/// The state once `wanted` holds.
async fn until(screen: &Screen, wanted: impl Fn(&Shown) -> bool) -> Shown {
    let mut states = screen.watch();
    let found = tokio::time::timeout(Duration::from_secs(10), states.wait_for(wanted))
        .await
        .expect("the state comes")
        .expect("the screen is alive");
    found.clone()
}

#[test]
fn a_chapter_that_is_not_downloaded_is_offline_and_not_an_error() {
    run(async {
        let (rig, _) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(settled(&screen).await, Shown::Offline(Offline::default()));
    });
}

#[test]
fn retry_reports_one_more_failed_try_each_time_the_server_still_does_not_answer() {
    run(async {
        let (rig, _) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        retried_to(&screen, after(1)).await;
        retried_to(&screen, after(2)).await;
        retried_to(&screen, after(3)).await;
    });
}

#[test]
fn retry_loads_the_chapter_when_the_server_answers() {
    run(async {
        let (rig, port) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        retried_to(&screen, after(1)).await;
        let back = server_back(port, 1).await;
        screen.retry();
        let found = until(&screen, |state| matches!(state, Shown::Loaded(_))).await;
        assert_eq!(opened(found).source, Source::Online);
        assert!(back.request_count(&route(1)).await >= 1);
    });
}

#[test]
fn the_chapter_loads_on_its_own_once_when_the_server_is_reachable_again() {
    run(async {
        let (rig, port) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let back = server_back(port, 1).await;
        assert_eq!(
            back.request_count(&route(1)).await,
            0,
            "nothing asked it yet"
        );
        rig.http.set_reachability(Reachability::Reachable);
        until(&screen, |state| matches!(state, Shown::Loaded(_))).await;
        assert_eq!(
            back.request_count(&route(1)).await,
            1,
            "one reload, no more"
        );
        // A later flap of the server does not reload a chapter that is open.
        rig.http.set_reachability(Reachability::Unreachable);
        rig.http.set_reachability(Reachability::Reachable);
        assert!(matches!(screen.state(), Shown::Loaded(_)));
    });
}

#[test]
fn the_reload_on_reconnect_shows_what_the_server_answers_even_after_a_failed_try() {
    run(async {
        let (rig, port) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        retried_to(&screen, after(1)).await;
        // The server answers a chapter it does not have: a code, not the offline state.
        let back = server_back(port, 2).await;
        rig.http.set_reachability(Reachability::Reachable);
        let found = until(&screen, |state| matches!(state, Shown::Failed(_))).await;
        assert!(matches!(found, Shown::Failed(_)));
        assert_eq!(back.request_count(&route(1)).await, 1);
    });
}

#[test]
fn closing_the_screen_cancels_the_wait_for_the_server() {
    run(async {
        let (rig, port) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let waiting = alive_tasks();
        screen.close();
        tasks_back_to(waiting.saturating_sub(1)).await;
        let back = server_back(port, 1).await;
        rig.http.set_reachability(Reachability::Reachable);
        tokio::task::yield_now().await;
        assert_eq!(
            back.request_count(&route(1)).await,
            0,
            "no reload after the close"
        );
        assert_eq!(screen.state(), Shown::Offline(Offline::default()));
    });
}

#[test]
fn a_chapter_change_while_offline_starts_the_count_again() {
    run(async {
        let (rig, _) = down().await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        retried_to(&screen, after(1)).await;
        screen.change_chapter(chapter(2));
        until(&screen, |state| *state == after(0)).await;
    });
}
