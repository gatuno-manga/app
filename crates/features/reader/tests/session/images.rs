//! The images of a text chapter (#785) over the real client: where a reference goes, what it
//! carries, and what is refused.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_images::{Directories, Images, MAX_FILE_BYTES};
use gatuno_reader::adapters::{DiskPages, ServerAddresses};
use gatuno_reader::application::Screen;
use gatuno_reader::domain::{
    ImageAddresses, ImageSource, PageError, PageFailure, PageFiles, Source, State as Shown,
};
use gatuno_session::{Cookies, Secret};
use gatuno_store::Migrations;
use gatuno_testkit::wiremock::{Request, ResponseTemplate};
use gatuno_testkit::{HttpMock, in_memory_store, signed_in_session};
use tokio::task::JoinHandle;

use super::common::{
    PNG, Rig, chapter, download_files, image_chapter, mount, request_arrived, rig, rig_signed_in,
    rig_signed_in_under, run, serve, settled, tasks_back_to, text_chapter, unreachable,
};
use super::raw;

type Answer = Result<PathBuf, PageError>;

const CREDENTIALS: [&str; 4] = [
    "authorization",
    "cookie",
    "x-device-id",
    "x-client-platform",
];

fn png() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(PNG.to_vec(), "image/png")
}

fn redirect(target: &str) -> ResponseTemplate {
    ResponseTemplate::new(302).insert_header("location", target)
}

fn source(reference: &str) -> ImageSource {
    ImageSource::new(reference).expect(reference)
}

/// The route of what chapter 1 holds, under the server.
fn under_chapter(name: &str) -> String {
    format!("/chapters/{}/{name}", chapter(1).as_str())
}

fn give_cookies(rig: &Rig) {
    let address = ServerOrigin::new(&rig.api.uri()).expect("origin");
    let jar = Cookies::new(address, Secret::new(b"sid=abc".to_vec()));
    rig.session.store_cookies(jar).expect("cookies");
}

/// Chapter 1, a text that shows one image per reference, open.
async fn open(rig: &Rig, references: &[&str]) -> Screen {
    let images = references
        .iter()
        .map(|each| format!("<p>text</p><blockquote><img src=\"{each}\"></blockquote>"));
    mount(
        rig,
        1,
        &text_chapter(1, "html", &images.collect::<String>()),
    )
    .await;
    let screen = rig.reader.open(chapter(1), None);
    assert!(matches!(settled(&screen).await, Shown::Loaded(_)));
    screen
}

fn ask(screen: &Arc<Screen>, reference: &str) -> JoinHandle<Answer> {
    let (screen, wanted) = (Arc::clone(screen), source(reference));
    tokio::spawn(async move { screen.image(&wanted).await })
}

fn carried(request: &Request) -> Vec<&'static str> {
    let names = CREDENTIALS.into_iter();
    names
        .filter(|name| request.headers.contains_key(*name))
        .collect()
}

/// The credentials of the one request `api` got for `route`.
async fn credentials_at(api: &HttpMock, route: &str) -> Vec<&'static str> {
    let seen = api.requests_to(route).await;
    assert_eq!(seen.len(), 1, "{route}");
    carried(&seen[0])
}

async fn refused(screen: &Screen, reference: &str, expected: PageError) {
    let answer = screen.image(&source(reference)).await;
    assert_eq!(answer, Err(expected), "{reference}");
}

fn cached_files(rig: &Rig) -> usize {
    std::fs::read_dir(rig.root.path().join("pages"))
        .map_or(0, |entries| entries.filter_map(Result::ok).count())
}

#[test]
fn a_relative_image_is_fetched_under_its_chapter_without_credentials() {
    run(async {
        let rig = rig_signed_in_under("/api").await;
        give_cookies(&rig);
        let body = text_chapter(1, "markdown", "![a](img/a%20b.png?v=1%2F2)");
        let route = format!("/api/chapters/{}", chapter(1).as_str());
        serve(
            &rig.api,
            &route,
            ResponseTemplate::new(200).set_body_json(&body),
        )
        .await;
        let image = format!("/api{}", under_chapter("img/a%20b.png"));
        serve(&rig.api, &image, png()).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let wanted = source("img/a%20b.png?v=1%2F2");
        let file = screen.image(&wanted).await.expect("file");
        assert_eq!(std::fs::read(&file).expect("bytes"), PNG);
        assert!(credentials_at(&rig.api, &image).await.is_empty());
        let seen = rig.api.requests_to(&image).await;
        assert_eq!(seen[0].url.query(), Some("v=1%2F2"));
        assert_eq!(screen.image(&wanted).await, Ok(file));
        assert_eq!(rig.api.request_count(&image).await, 1, "cached");
    });
}

#[test]
fn an_image_on_another_host_or_port_is_fetched_without_credentials() {
    run(async {
        let (rig, other) = (rig_signed_in().await, HttpMock::start().await);
        give_cookies(&rig);
        serve(&other, "/x.png", png()).await;
        // The same host on another port is another origin.
        let reference = format!("{}/x.png", other.uri());
        let screen = open(&rig, &[&reference]).await;
        screen.image(&source(&reference)).await.expect("file");
        assert!(credentials_at(&other, "/x.png").await.is_empty());
    });
}

#[test]
fn a_redirect_off_the_server_is_followed_without_credentials() {
    run(async {
        let (rig, other) = (rig_signed_in().await, HttpMock::start().await);
        give_cookies(&rig);
        let target = format!("{}/x.png", other.uri());
        serve(&rig.api, &under_chapter("x.png"), redirect(&target)).await;
        serve(&other, "/x.png", png()).await;
        let screen = open(&rig, &["x.png"]).await;
        screen.image(&source("x.png")).await.expect("file");
        let first = credentials_at(&rig.api, &under_chapter("x.png")).await;
        assert!(first.is_empty());
        assert!(credentials_at(&other, "/x.png").await.is_empty());
    });
}

/// The api signs the user out of every device on this `GET`, with the bearer alone.
const LOGOUT_ALL: &str = "/api/auth/logout-all";

#[test]
fn an_image_that_names_a_route_of_the_server_does_not_act_for_the_user() {
    run(async {
        let rig = rig_signed_in().await;
        give_cookies(&rig);
        let refusal = ResponseTemplate::new(401);
        serve(&rig.api, LOGOUT_ALL, refusal).await;
        let reference = format!("{}{LOGOUT_ALL}", rig.api.uri());
        let screen = open(&rig, &[&reference]).await;
        let before = rig.api.requests_without_probe().await.len();
        refused(&screen, &reference, PageError::Miss).await;
        // One request with nothing in it: the 401 neither refreshes the session nor ends it.
        assert!(credentials_at(&rig.api, LOGOUT_ALL).await.is_empty());
        assert_eq!(rig.api.requests_without_probe().await.len(), before + 1);
        let origin = ServerOrigin::new(&rig.api.uri()).expect("origin");
        assert!(rig.session.access_token_for(&origin).is_some());
    });
}

#[test]
fn another_host_that_redirects_to_the_server_does_not_act_for_the_user() {
    run(async {
        let (rig, other) = (rig_signed_in().await, HttpMock::start().await);
        give_cookies(&rig);
        serve(&rig.api, LOGOUT_ALL, png()).await;
        let target = format!("{}{LOGOUT_ALL}", rig.api.uri());
        serve(&other, "/x.png", redirect(&target)).await;
        let reference = format!("{}/x.png", other.uri());
        let screen = open(&rig, &[&reference]).await;
        screen.image(&source(&reference)).await.expect("file");
        assert!(credentials_at(&other, "/x.png").await.is_empty());
        assert!(credentials_at(&rig.api, LOGOUT_ALL).await.is_empty());
    });
}

/// Every https request is redirected to http, and an http one gets the image.
fn downgrade(sent: &SentRequest) -> ReplyFuture {
    let mut reply = WireResponse {
        status: 200_u16.try_into().expect("status"),
        headers: gatuno_testkit::wiremock::http::HeaderMap::new(),
        body: PNG.into(),
    };
    if sent.url.scheme() == "https" {
        reply.status = 302_u16.try_into().expect("status");
        let target = "http://host.example/x.png".parse().expect("header");
        reply.headers.insert("location", target);
    }
    Box::pin(async move { Ok(reply) })
}

/// What fetching `reference` gives on a server that is `https` and redirects to http, and the
/// scheme of every request.
async fn downgraded(reference: &str) -> (Result<PathBuf, PageFailure>, Vec<String>) {
    let address = ServerAddress::new("https://host.example/api").expect("address");
    let session = signed_in_session(address.origin()).expect("session");
    let config = Config::new(session, Some(address), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, |sent| downgrade(&sent));
    let (http, root) = (Arc::new(http), tempfile::TempDir::new().expect("dir"));
    let directories = Directories {
        covers: root.path().join("covers"),
        pages: root.path().join("pages"),
    };
    let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
    let images = Images::build(directories, database, Arc::clone(&http));
    let addresses = ServerAddresses::new(Arc::clone(&http));
    let request = addresses.address(&chapter(1), &source(reference));
    let pages = DiskPages::new(Arc::new(images));
    let answer = pages.fetch(&request.expect("url")).await;
    let sent = http.recorded().into_iter();
    (
        answer,
        sent.map(|each| each.url.scheme().to_owned()).collect(),
    )
}

#[test]
fn a_redirect_from_https_to_http_is_refused() {
    for reference in ["x.png", "https://cdn.example/x.png"] {
        let (answer, schemes) = run(downgraded(reference));
        assert_eq!(answer, Err(PageFailure::Miss), "{reference}");
        assert_eq!(schemes, ["https"], "{reference}");
    }
}

#[test]
fn a_reference_the_open_chapter_does_not_show_asks_nothing() {
    run(async {
        let rig = rig_signed_in().await;
        let screen = open(&rig, &["shown.png"]).await;
        let before = rig.api.requests_without_probe().await.len();
        let hidden = screen.image(&source("hidden.png")).await;
        assert_eq!(hidden, Err(PageError::OutOfRange));
        mount(&rig, 2, &image_chapter(2, 1)).await;
        screen.change_chapter(chapter(2));
        settled(&screen).await;
        let old = screen.image(&source("shown.png")).await;
        assert_eq!(old, Err(PageError::OutOfRange));
        let after = rig.api.requests_without_probe().await.len();
        assert_eq!(after, before + 1, "only chapter 2 was asked for");
    });
}

#[test]
fn a_reference_with_a_password_or_over_the_limit_asks_nothing() {
    run(async {
        let (rig, other) = (rig_signed_in().await, HttpMock::start().await);
        let port = other.uri().replace("http://", "");
        let password = format!("http://user:pass@{port}/x.png");
        let long = format!("http://{port}/{}", "a".repeat(100_000));
        let screen = open(&rig, &[&password, &long]).await;
        refused(&screen, &password, PageError::Miss).await;
        refused(&screen, &long, PageError::Miss).await;
        assert!(other.requests_without_probe().await.is_empty());
    });
}

#[test]
fn an_answer_that_arrives_after_the_user_or_the_server_changed_is_neither_shown_nor_stored() {
    run(async {
        let rig = rig_signed_in().await;
        let slow = png().set_delay(Duration::from_millis(400));
        serve(&rig.api, &under_chapter("x.png"), slow).await;
        let screen = Arc::new(open(&rig, &["x.png"]).await);
        let asked = ask(&screen, "x.png");
        request_arrived(&rig.api, &under_chapter("x.png"), 1).await;
        // Sign-out and a server change both start with this step.
        let _tokens = rig.session.detach();
        assert_eq!(asked.await.expect("task"), Err(PageError::Miss));
        assert_eq!(cached_files(&rig), 0);
        // The next request is the new session's own, with nothing of the old one.
        screen.image(&source("x.png")).await.expect("file");
        let seen = rig.api.requests_to(&under_chapter("x.png")).await;
        assert_eq!(seen.len(), 2);
        assert!(!seen[1].headers.contains_key("authorization"));
        assert!(!seen[1].headers.contains_key("cookie"));
    });
}

#[test]
fn a_change_of_chapter_or_the_close_ends_a_request_in_flight() {
    run(async {
        let rig = rig().await;
        let slow = png().set_delay(Duration::from_secs(60));
        serve(&rig.api, &under_chapter("x.png"), slow).await;
        mount(&rig, 2, &image_chapter(2, 1)).await;
        let screen = Arc::new(open(&rig, &["x.png"]).await);
        let asked = ask(&screen, "x.png");
        request_arrived(&rig.api, &under_chapter("x.png"), 1).await;
        screen.change_chapter(chapter(2));
        assert_eq!(asked.await.expect("task"), Err(PageError::Superseded));
        screen.change_chapter(chapter(1));
        settled(&screen).await;
        let again = ask(&screen, "x.png");
        request_arrived(&rig.api, &under_chapter("x.png"), 2).await;
        screen.close();
        assert_eq!(again.await.expect("task"), Err(PageError::Closed));
        let closed = screen.image(&source("x.png")).await;
        assert_eq!(closed, Err(PageError::Closed));
    });
}

#[test]
fn a_dropped_request_stops_its_download() {
    run(async {
        let rig = rig().await;
        let slow = png().set_delay(Duration::from_secs(60));
        serve(&rig.api, &under_chapter("x.png"), slow).await;
        let screen = Arc::new(open(&rig, &["x.png"]).await);
        let baseline = super::common::alive_tasks();
        let asked = ask(&screen, "x.png");
        request_arrived(&rig.api, &under_chapter("x.png"), 1).await;
        asked.abort();
        tasks_back_to(baseline + 1).await;
        assert_eq!(cached_files(&rig), 0);
    });
}

#[test]
fn an_answer_that_is_not_an_image_is_refused_and_not_stored() {
    run(async {
        let rig = rig().await;
        let page = ResponseTemplate::new(200).set_body_raw("<html>", "text/html");
        serve(&rig.api, &under_chapter("page"), page).await;
        let untyped = ResponseTemplate::new(200).set_body_raw("MZ..", "application/octet-stream");
        serve(&rig.api, &under_chapter("untyped"), untyped).await;
        let screen = open(&rig, &["page", "untyped", "gone.png"]).await;
        refused(&screen, "page", PageError::NotAnImage).await;
        refused(&screen, "untyped", PageError::NotAnImage).await;
        refused(&screen, "gone.png", PageError::Miss).await;
        assert_eq!(cached_files(&rig), 0);
    });
}

#[test]
fn an_answer_that_declares_more_than_the_limit_is_refused_before_its_body() {
    run(async {
        let rig = rig().await;
        let head = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: image/png\r\ncontent-length: {}\r\n\r\n",
            MAX_FILE_BYTES + 1
        );
        // The body never comes.
        let huge = raw::serve(raw::Script {
            first: head.into_bytes(),
            then: None,
        })
        .await;
        let huge = format!("{}/huge.png", huge.address);
        let screen = open(&rig, &[&huge]).await;
        refused(&screen, &huge, PageError::TooLarge).await;
        assert_eq!(cached_files(&rig), 0);
    });
}

#[test]
fn a_body_that_outgrows_the_limit_with_no_declared_length_is_refused() {
    run(async {
        let rig = rig().await;
        let size = usize::try_from(MAX_FILE_BYTES).expect("size") + 1;
        let first = b"HTTP/1.1 200 OK\r\ncontent-type: image/png\r\nconnection: close\r\n\r\n";
        let huge = raw::serve(raw::Script {
            first: first.to_vec(),
            then: Some(vec![b'x'; size]),
        })
        .await;
        let huge = format!("{}/huge.png", huge.address);
        let screen = open(&rig, &[&huge]).await;
        let answer = screen.image(&source(&huge)).await;
        assert_eq!(answer, Err(PageError::TooLarge));
        assert_eq!(cached_files(&rig), 0);
    });
}

#[test]
fn nothing_is_asked_or_read_while_the_server_does_not_answer() {
    run(async {
        let rig = rig().await;
        serve(&rig.api, &under_chapter("x.png"), png()).await;
        let screen = open(&rig, &["x.png"]).await;
        screen.image(&source("x.png")).await.expect("file");
        unreachable(&rig);
        let answer = screen.image(&source("x.png")).await;
        assert_eq!(answer, Err(PageError::Offline));
        assert_eq!(rig.api.request_count(&under_chapter("x.png")).await, 1);
    });
}

#[test]
fn a_downloaded_text_chapter_asks_the_server_for_its_images() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &text_chapter(1, "markdown", "![a](x.png)")).await;
        serve(&rig.api, &under_chapter("x.png"), png()).await;
        download_files(&rig, 1, &[]).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert!(matches!(state, Shown::Loaded(found) if found.source == Source::Downloaded));
        screen.image(&source("x.png")).await.expect("file");
    });
}

#[test]
fn a_file_reported_gone_or_undecodable_is_downloaded_again() {
    run(async {
        let rig = rig().await;
        serve(&rig.api, &under_chapter("x.png"), png()).await;
        let screen = open(&rig, &["x.png"]).await;
        let wanted = source("x.png");
        let file = screen.image(&wanted).await.expect("file");
        std::fs::remove_file(&file).expect("removed");
        screen.report_image_missing(&wanted);
        screen.image(&wanted).await.expect("again");
        assert_eq!(rig.api.request_count(&under_chapter("x.png")).await, 2);
        screen.report_image_undecodable(&wanted);
        screen.image(&wanted).await.expect("once more");
        assert_eq!(rig.api.request_count(&under_chapter("x.png")).await, 3);
        // The server really serves it broken: it is not fetched in a loop.
        screen.report_image_undecodable(&wanted);
        screen.image(&wanted).await.expect("kept");
        assert_eq!(rig.api.request_count(&under_chapter("x.png")).await, 3);
    });
}

/// Chapter 1 with ten images on a host that never ends its answers, all asked for.
async fn ten_held(rig: &Rig, host: &raw::Raw) -> (Arc<Screen>, Vec<JoinHandle<Answer>>) {
    let references: Vec<String> = (0..10)
        .map(|number| format!("{}/{number}.png", host.address))
        .collect();
    let shown: Vec<&str> = references.iter().map(String::as_str).collect();
    let screen = Arc::new(open(rig, &shown).await);
    let asked = shown.iter().map(|each| ask(&screen, each)).collect();
    (screen, asked)
}

fn requests_at(host: &raw::Raw) -> usize {
    host.heads.lock().expect("lock").len()
}

async fn four_arrived(host: &raw::Raw) {
    while requests_at(host) < 4 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// A host that sends the head of an image and never its body.
async fn holding_host() -> raw::Raw {
    let head = b"HTTP/1.1 200 OK\r\ncontent-type: image/png\r\ncontent-length: 9\r\n\r\n";
    raw::serve(raw::Script {
        first: head.to_vec(),
        then: None,
    })
    .await
}

async fn all_superseded(asked: Vec<JoinHandle<Answer>>) {
    for each in asked {
        assert_eq!(each.await.expect("task"), Err(PageError::Superseded));
    }
}

#[test]
fn four_images_are_fetched_at_once_and_leaving_the_chapter_releases_the_rest() {
    run(async {
        let (rig, host) = (rig().await, holding_host().await);
        let next = text_chapter(2, "html", "<img src=\"y.png\">");
        mount(&rig, 2, &next).await;
        let route = format!("/chapters/{}/y.png", chapter(2).as_str());
        serve(&rig.api, &route, png()).await;
        let (screen, asked) = ten_held(&rig, &host).await;
        let four = tokio::time::timeout(Duration::from_secs(2), four_arrived(&host));
        four.await.expect("four requests");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(requests_at(&host), 4);
        screen.change_chapter(chapter(2));
        all_superseded(asked).await;
        settled(&screen).await;
        screen.image(&source("y.png")).await.expect("a free place");
        assert_eq!(requests_at(&host), 4, "no waiting one was sent");
    });
}
