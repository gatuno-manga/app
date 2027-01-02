//! Tests of the reader screen bindings: the object over the real crates and a scripted server.

#![expect(
    clippy::too_many_lines,
    reason = "the wiring of a test names every real crate it runs over"
)]

use std::sync::Arc;

use bytes::Bytes;
use gatuno_core::{ChapterId, ErrorCode, ServerOrigin};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, Session, TestAuth};
use gatuno_store::{Database, Migrations};
use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

use super::{
    Reader, ReaderBody, ReaderChapter, ReaderContentType, ReaderDocumentError,
    ReaderDocumentFormat, ReaderNeighbour, ReaderPageError, ReaderPlace, ReaderScanGroup,
    ReaderSource, ReaderState, ReaderTextRefusal, TextFormat,
};
use crate::gate::Gate;

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
const TEXT: &str = "c0000000-0000-4000-8000-000000000002";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";

/// A secret store with nothing in it.
#[derive(Debug)]
struct Empty;

impl SecretStore for Empty {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

fn reply(status: StatusCode, content_type: &'static str, body: Bytes) -> ReplyFuture {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    Box::pin(async move {
        Ok(WireResponse {
            status,
            headers,
            body,
        })
    })
}

/// The server: one image chapter of two pages, and the pages.
fn server(sent: &SentRequest) -> ReplyFuture {
    let route = sent.url.path();
    if route == format!("/chapters/{ONE}") {
        let body = serde_json_body();
        return reply(StatusCode::OK, "application/json", Bytes::from(body));
    }
    if route == format!("/chapters/{TEXT}") {
        return reply(StatusCode::OK, "application/json", Bytes::from(text_body()));
    }
    if route == format!("/chapters/{TEXT}/a%20b.png") {
        return reply(StatusCode::OK, "image/png", Bytes::from_static(PNG));
    }
    if route.starts_with("/pages/") {
        return reply(StatusCode::OK, "image/png", Bytes::from_static(PNG));
    }
    reply(StatusCode::NOT_FOUND, "text/plain", Bytes::new())
}

/// Written by hand, as the testkit is out of reach below `src/`: the fields of a chapter the app
/// reads.
fn serde_json_body() -> String {
    let pages = r#"[{"id":0,"index":0,"path":"/pages/a.png","metadata":{"width":800,"height":1200,"blurHash":"LEHV6n"}},{"id":1,"index":1,"path":"/pages/b.png"}]"#;
    let groups = r#"[{"id":"g1","name":"Alpha","url":"https://alpha.example"},{"id":"g2","name":"Beta","url":"javascript:alert(1)"}]"#;
    format!(
        r#"{{"id":"{ONE}","bookId":"123e4567-e89b-12d3-a456-426614174001","title":"One","index":"1.00000","languageCode":"pt-BR","contentType":"image","scrapingStatus":"ready","pages":{pages},"scanGroups":{groups}}}"#
    )
}

fn text_body() -> String {
    format!(
        r#"{{"id":"{TEXT}","bookId":"123e4567-e89b-12d3-a456-426614174001","title":"Two","index":"2.00000","languageCode":"pt-BR","contentType":"text","scrapingStatus":"ready","content":"![a](a%20b.png)","contentFormat":"markdown"}}"#
    )
}

pub(super) fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// The reader over the real `content`, `downloads` and `images` crates and the scripted server.
pub(super) fn wired(runtime: &Runtime, directory: &TempDir, gate: Gate) -> Reader {
    let _context = runtime.enter();
    let origin = ServerOrigin::new("https://gatuno.example").unwrap();
    let session = Session::with_auth_state(Arc::new(Empty), origin.clone(), &TestAuth::SignedOut);
    let session = Arc::new(session.unwrap());
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, |sent| server(&sent));
    let http = Arc::new(http);
    let sets = [
        gatuno_content::Content::set(),
        gatuno_downloads::Downloads::set(),
        gatuno_images::Images::set(),
        gatuno_progress::Progress::set(),
    ];
    let database = Arc::new(Database::open_in_memory(&sets).unwrap());
    let directories = gatuno_images::Directories {
        covers: directory.path().join("covers"),
        pages: directory.path().join("pages"),
    };
    let images =
        gatuno_images::Images::build(directories, Arc::clone(&database), Arc::clone(&http));
    let images = Arc::new(images);
    let settings =
        gatuno_preferences::open(directory.path().join("settings.json"), Arc::new(Empty));
    let content = gatuno_content::Content::build(gatuno_content::Wiring {
        database: Arc::clone(&database),
        session: Arc::clone(&session),
        http: Arc::clone(&http),
        settings: Arc::new(settings),
    });
    let content = Arc::new(content);
    let covers = gatuno_content::StoredCovers::new(Arc::clone(&database), Arc::clone(&images));
    let database_for_progress = Arc::clone(&database);
    let downloads = gatuno_downloads::Downloads::build(gatuno_downloads::Wiring {
        database,
        content: Arc::clone(&content),
        covers: Arc::new(covers),
        directory: directory.path().join("downloads"),
        session: Arc::clone(&session),
    });
    let reading = gatuno_downloads::Reading::build(Arc::new(downloads), Arc::clone(&content));
    let progress = gatuno_progress::Progress::build(database_for_progress, Arc::clone(&session));
    let wiring = gatuno_reader::Wiring {
        content,
        reading: Arc::new(reading),
        images,
        progress: Arc::new(progress),
        http,
        documents: directory.path().join("documents"),
        runtime: runtime.handle().clone(),
    };
    Reader {
        inner: gatuno_reader::Reader::build(wiring),
        gate,
    }
}

fn chapter() -> ChapterId {
    ChapterId::new(ONE).unwrap()
}

fn loaded(runtime: &Runtime, state: impl Fn() -> ReaderState) -> ReaderChapter {
    runtime.block_on(until_loaded(state))
}

async fn until_loaded(state: impl Fn() -> ReaderState) -> ReaderChapter {
    let mut found = state();
    let mut tries = 0_u32;
    while !matches!(found, ReaderState::Loaded { .. }) && tries < 200 {
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        found = state();
        tries = tries.saturating_add(1);
    }
    match found {
        ReaderState::Loaded { chapter } => chapter,
        _ => unreachable_state(),
    }
}

fn unreachable_state() -> ReaderChapter {
    ReaderChapter {
        chapter_id: chapter(),
        book_id: gatuno_core::BookId::new("123e4567-e89b-12d3-a456-426614174001").unwrap(),
        title: None,
        book_title: None,
        number: String::new(),
        content_type: ReaderContentType::Text,
        source: ReaderSource::Downloaded,
        pages: Vec::new(),
        start_page: u32::MAX,
        previous: ReaderNeighbour::None,
        next: ReaderNeighbour::None,
        body: ReaderBody::Pages,
        scan_groups: Vec::new(),
        next_name: None,
    }
}

fn assert_pages(found: &ReaderChapter) {
    let first = found.pages.first().unwrap();
    assert_eq!((first.width, first.height), (Some(800), Some(1200)));
    assert_eq!(first.blur_hash.as_deref(), Some("LEHV6n"));
    assert_eq!(found.pages.get(1).map(|page| page.width), Some(None));
}

#[test]
fn the_screen_starts_loading_and_opens_the_chapter_with_typed_values() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let reader = wired(&runtime, &directory, gate);
    let screen = reader.open(chapter(), Some(1)).unwrap();
    assert_eq!(screen.state().unwrap(), ReaderState::Loading);
    let found = loaded(&runtime, || screen.state().unwrap());
    assert_eq!(found.content_type, ReaderContentType::Image);
    assert_eq!(found.source, ReaderSource::Online);
    assert_eq!(found.start_page, 1);
    assert_pages(&found);
    assert_eq!(found.body, ReaderBody::Pages);
    let file = runtime.block_on(screen.page_file(0)).unwrap();
    assert!(std::path::Path::new(&file).starts_with(directory.path().join("pages")));
    assert_eq!(
        runtime.block_on(screen.page_file(2)),
        Err(ReaderPageError::OutOfRange)
    );
}

#[test]
fn the_scan_groups_cross_with_a_link_only_when_it_is_a_web_address() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let reader = wired(&runtime, &directory, Gate::new(runtime.handle().clone()));
    let screen = reader.open(chapter(), None).unwrap();
    let found = loaded(&runtime, || screen.state().unwrap());
    let group = |name: &str, link: Option<&str>| ReaderScanGroup {
        name: name.to_owned(),
        link: link.map(|url| gatuno_reader::domain::LinkTarget::new(url).unwrap()),
    };
    let expected = [
        group("Alpha", Some("https://alpha.example")),
        group("Beta", None),
    ];
    assert_eq!(found.scan_groups, expected);
}

#[test]
fn the_page_visible_command_moves_the_current_page() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let reader = wired(&runtime, &directory, gate);
    let screen = reader.open(chapter(), Some(1)).unwrap();
    loaded(&runtime, || screen.state().unwrap());
    assert_eq!(screen.current_page().unwrap(), 1);
    screen.page_visible(0).unwrap();
    assert_eq!(screen.current_page().unwrap(), 0);
}

#[test]
fn the_finished_command_answers_for_an_open_and_for_a_closed_chapter() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let reader = wired(&runtime, &directory, gate);
    let screen = reader.open(chapter(), None).unwrap();
    loaded(&runtime, || screen.state().unwrap());
    assert_eq!(runtime.block_on(screen.mark_finished()), Ok(()));
    screen.finish().unwrap();
    assert_eq!(runtime.block_on(screen.mark_finished()), Ok(()));
}

#[test]
fn an_image_chapter_has_no_document() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let screen = wired(&runtime, &directory, gate)
        .open(chapter(), None)
        .unwrap();
    loaded(&runtime, || screen.state().unwrap());
    assert_eq!(
        runtime.block_on(screen.document_file()),
        Err(ReaderDocumentError::NotADocument)
    );
}

#[test]
fn a_closed_screen_answers_closed_and_a_refusing_gate_is_a_shared_code() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let reader = wired(&runtime, &directory, gate.clone());
    let screen = reader.open(chapter(), None).unwrap();
    loaded(&runtime, || screen.state().unwrap());
    screen.finish().unwrap();
    assert_eq!(
        runtime.block_on(screen.page_file(0)),
        Err(ReaderPageError::Closed)
    );
    gate.refuse(ErrorCode::ChangingServer);
    assert_eq!(
        runtime.block_on(screen.page_file(0)),
        Err(ReaderPageError::Shared {
            code: ErrorCode::ChangingServer
        })
    );
    assert_eq!(screen.retry(), Err(ErrorCode::ChangingServer));
    assert_eq!(screen.page_visible(1), Err(ErrorCode::ChangingServer));
    assert_eq!(screen.current_page(), Err(ErrorCode::ChangingServer));
    assert_eq!(
        runtime.block_on(screen.mark_finished()),
        Err(ErrorCode::ChangingServer)
    );
    assert!(reader.open(chapter(), None).is_err());
}

#[test]
fn every_failure_and_state_of_the_crate_maps_to_its_own_variant() {
    use gatuno_reader::domain as model;
    let failed = model::State::Failed(ErrorCode::NotFound);
    assert_eq!(
        ReaderState::from(&failed),
        ReaderState::Failed {
            code: ErrorCode::NotFound
        }
    );
    let offline = model::State::Offline(model::Offline { still_offline: 2 });
    assert_eq!(
        ReaderState::from(&offline),
        ReaderState::Offline { still_offline: 2 }
    );
    let chapter = chapter();
    let neighbours = [
        (model::Neighbour::None, ReaderNeighbour::None),
        (
            model::Neighbour::Available(chapter.clone()),
            ReaderNeighbour::Available {
                chapter_id: chapter.clone(),
            },
        ),
        (
            model::Neighbour::NotDownloaded(chapter.clone()),
            ReaderNeighbour::NotDownloaded {
                chapter_id: chapter,
            },
        ),
    ];
    for (inner, mapped) in neighbours {
        assert_eq!(ReaderNeighbour::from(&inner), mapped);
    }
    let errors = [
        (model::PageError::Offline, ReaderPageError::Offline),
        (model::PageError::TooLarge, ReaderPageError::TooLarge),
        (model::PageError::NotAnImage, ReaderPageError::NotAnImage),
        (model::PageError::NotLoaded, ReaderPageError::NotLoaded),
        (
            model::PageError::Code(ErrorCode::Transient),
            ReaderPageError::Shared {
                code: ErrorCode::Transient,
            },
        ),
    ];
    for (inner, mapped) in errors {
        assert_eq!(ReaderPageError::from(inner), mapped);
    }
}

#[test]
fn the_body_of_a_chapter_and_the_document_errors_map_to_their_own_variants() {
    use gatuno_content::DocumentFormat;
    use gatuno_reader::domain as model;
    use std::sync::Arc;
    let refused = model::Body::Text(model::TextBody {
        format: model::TextFormat::Html,
        document: Err(model::ParseError::TooLarge),
        position: Arc::new(model::TextPosition::of("", None)),
        start: model::Place::TOP,
    });
    assert_eq!(
        ReaderBody::from(&refused),
        ReaderBody::TextRefused {
            format: TextFormat::Html,
            reason: ReaderTextRefusal::TooLarge
        }
    );
    let parsed = model::Body::Text(model::TextBody {
        format: model::TextFormat::Plain,
        document: Ok(Arc::new(model::Document::default())),
        position: Arc::new(model::TextPosition::of("", None)),
        start: model::Place {
            block: 3,
            thousandths: 250,
        },
    });
    assert!(matches!(
        ReaderBody::from(&parsed),
        ReaderBody::Text {
            format: TextFormat::Plain,
            start: ReaderPlace {
                block: 3,
                thousandths: 250
            },
            ..
        }
    ));
    let document = model::Body::Document {
        format: DocumentFormat::Epub,
        size_bytes: Some(7),
    };
    assert_eq!(
        ReaderBody::from(&document),
        ReaderBody::Document {
            format: ReaderDocumentFormat::Epub,
            size_bytes: Some(7)
        }
    );
    let errors = [
        (model::DocumentError::Offline, ReaderDocumentError::Offline),
        (
            model::DocumentError::TooLarge,
            ReaderDocumentError::TooLarge,
        ),
        (
            model::DocumentError::NotTheFormat,
            ReaderDocumentError::NotTheFormat,
        ),
        (
            model::DocumentError::Code(ErrorCode::NotFound),
            ReaderDocumentError::Shared {
                code: ErrorCode::NotFound,
            },
        ),
    ];
    for (inner, mapped) in errors {
        assert_eq!(ReaderDocumentError::from(inner), mapped);
    }
}

#[test]
fn an_image_of_the_text_is_a_file_and_another_reference_is_out_of_range() {
    use gatuno_reader::domain::ImageSource;
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let reader = wired(&runtime, &directory, Gate::new(runtime.handle().clone()));
    let screen = reader.open(ChapterId::new(TEXT).unwrap(), None).unwrap();
    loaded(&runtime, || screen.state().unwrap());
    let (shown, other) = (
        ImageSource::new("a%20b.png").unwrap(),
        ImageSource::new("b.png").unwrap(),
    );
    let file = runtime.block_on(screen.image_file(shown.clone())).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), PNG);
    let refused = runtime.block_on(screen.image_file(other));
    assert_eq!(refused, Err(ReaderPageError::OutOfRange));
    std::fs::remove_file(&file).unwrap();
    runtime
        .block_on(screen.report_image_missing(shown.clone()))
        .unwrap();
    let again = runtime.block_on(screen.image_file(shown.clone())).unwrap();
    assert!(std::path::Path::new(&again).exists());
    runtime
        .block_on(screen.report_image_undecodable(shown))
        .unwrap();
    assert!(!std::path::Path::new(&again).exists());
}
