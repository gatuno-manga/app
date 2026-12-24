//! What a text or document chapter holds (#753): the parsed text in the loaded state, and the
//! file of a document, from the download or the server.

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gatuno_content::DocumentFormat;
use gatuno_core::ErrorCode;
use gatuno_downloads::{Availability, Reading};
use gatuno_reader::adapters::{DiskDocuments, KEPT_FILES};
use gatuno_reader::domain::{
    Block, Body, DocumentError, DocumentFailure, DocumentFiles, DocumentRequest, Failure,
    MAX_DOCUMENT_BYTES, ParseError, Source, State as Shown, TextBody, TextFormat,
};
use gatuno_testkit::wiremock::ResponseTemplate;

use super::common::{
    PDF, chapter, document_chapter, download_files, mount, mount_images, rig, run, serve, settled,
    text_chapter, unreachable,
};

fn loaded(state: &Shown) -> &gatuno_reader::domain::Loaded {
    match state {
        Shown::Loaded(found) => found,
        other => panic!("the chapter did not open: {other:?}"),
    }
}

fn text_of(opened: &gatuno_reader::domain::Loaded) -> &TextBody {
    match &opened.body {
        Body::Text(text) => text,
        other => panic!("not a text body: {other:?}"),
    }
}

async fn serve_pdf(rig: &super::common::Rig, name: &str) {
    let answer = ResponseTemplate::new(200).set_body_raw(PDF.to_vec(), "application/pdf");
    serve(&rig.api, &format!("/files/{name}"), answer).await;
}

fn documents_in(rig: &super::common::Rig) -> usize {
    let found = std::fs::read_dir(rig.root.path().join("documents"));
    found.map_or(0, |entries| entries.filter_map(Result::ok).count())
}

#[test]
fn a_text_chapter_opens_with_its_format_and_its_parsed_document() {
    run(async {
        let rig = rig().await;
        mount(
            &rig,
            1,
            &text_chapter(1, "markdown", "# Title\n\nBody text."),
        )
        .await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        let opened = loaded(&state);
        let text = text_of(opened);
        assert_eq!(text.format, TextFormat::Markdown);
        let document = text.document.as_ref().expect("parsed");
        assert_eq!(document.blocks.len(), 2);
        assert!(matches!(
            document.blocks.first(),
            Some(Block::Heading { .. })
        ));
        assert!(opened.pages.is_empty());
    });
}

#[test]
fn a_text_over_the_parser_limit_is_a_typed_failure_in_the_loaded_state() {
    run(async {
        let rig = rig().await;
        let big = "a".repeat(gatuno_reader::domain::MAX_INPUT_BYTES + 1);
        mount(&rig, 1, &text_chapter(1, "plain", &big)).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        let text = text_of(loaded(&state));
        assert_eq!(text.format, TextFormat::Plain);
        assert_eq!(text.document, Err(ParseError::TooLarge));
    });
}

#[test]
fn a_downloaded_text_chapter_opens_offline_with_its_text() {
    run(async {
        let rig = rig().await;
        mount(
            &rig,
            1,
            &text_chapter(1, "html", "<p>Downloaded <b>text</b></p>"),
        )
        .await;
        download_files(&rig, 1, &[]).await;
        unreachable(&rig);
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Downloaded);
        let text = text_of(loaded(&state));
        assert_eq!(text.format, TextFormat::Html);
        assert_eq!(text.document.as_ref().expect("parsed").blocks.len(), 1);
    });
}

#[test]
fn a_document_chapter_reports_its_format_and_fetches_its_file_once() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        serve_pdf(&rig, "one.pdf").await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(
            loaded(&state).body,
            Body::Document {
                format: DocumentFormat::Pdf,
                size_bytes: None
            }
        );
        let file = screen.document().await.expect("file");
        assert!(file.starts_with(rig.root.path().join("documents")));
        assert_eq!(file.extension().and_then(|each| each.to_str()), Some("pdf"));
        assert_eq!(std::fs::read(&file).expect("bytes"), PDF);
        let again = screen.document().await.expect("cached");
        assert_eq!(again, file);
        assert_eq!(rig.api.request_count("/files/one.pdf").await, 1);
    });
}

#[test]
fn a_downloaded_document_is_the_file_of_the_download_with_no_request() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "epub", "one.epub")).await;
        let files = download_files(&rig, 1, &[("document.epub", b"PK\x03\x04zip")]).await;
        unreachable(&rig);
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Downloaded);
        assert_eq!(screen.document().await.expect("file"), files[0]);
        assert_eq!(rig.api.request_count("/files/one.epub").await, 0);
    });
}

#[test]
fn a_downloaded_document_that_is_gone_is_read_online_and_the_download_is_paused() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        serve_pdf(&rig, "one.pdf").await;
        let files = download_files(&rig, 1, &[("document.pdf", PDF)]).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        std::fs::remove_file(&files[0]).expect("deleted");
        let file = screen.document().await.expect("read online");
        assert!(file.starts_with(rig.root.path().join("documents")));
        assert_eq!(rig.api.request_count("/files/one.pdf").await, 1);
        let reading = Reading::build(Arc::clone(&rig.downloads), Arc::clone(&rig.content));
        let availability = reading.availability(&chapter(1)).expect("availability");
        assert_eq!(availability, Availability::NotDownloaded, "paused");
    });
}

#[test]
fn a_cached_document_that_is_gone_when_opened_is_fetched_again_once() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        serve_pdf(&rig, "one.pdf").await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let file = screen.document().await.expect("file");
        std::fs::remove_file(&file).expect("deleted");
        screen.report_document_missing().await;
        let again = screen.document().await.expect("fetched again");
        assert_eq!(std::fs::read(&again).expect("bytes"), PDF);
        assert_eq!(rig.api.request_count("/files/one.pdf").await, 2);
    });
}

#[test]
fn a_document_is_not_read_while_the_server_does_not_answer() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        serve_pdf(&rig, "one.pdf").await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.document().await.expect("file");
        unreachable(&rig);
        assert_eq!(screen.document().await, Err(DocumentError::Offline));
        assert_eq!(rig.api.request_count("/files/one.pdf").await, 1);
    });
}

#[test]
fn an_online_document_chapter_cached_offline_does_not_open() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        rig.content
            .chapter_manifest(&chapter(1))
            .await
            .expect("manifest");
        let rig = rig.offline();
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(settled(&screen).await, Shown::Failed(Failure::Offline));
    });
}

#[test]
fn a_response_that_is_not_the_format_is_refused_and_leaves_nothing() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        let page =
            ResponseTemplate::new(200).set_body_raw(b"<html>login</html>".to_vec(), "text/html");
        serve(&rig.api, "/files/one.pdf", page).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        assert_eq!(screen.document().await, Err(DocumentError::NotTheFormat));
        assert_eq!(documents_in(&rig), 0);
    });
}

#[test]
fn a_server_failure_is_a_typed_code() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &document_chapter(1, "pdf", "one.pdf")).await;
        serve(&rig.api, "/files/one.pdf", ResponseTemplate::new(404)).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        assert_eq!(
            screen.document().await,
            Err(DocumentError::Code(ErrorCode::NotFound))
        );
        assert_eq!(documents_in(&rig), 0);
    });
}

#[test]
fn only_a_document_chapter_has_a_document() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        mount(&rig, 2, &text_chapter(2, "plain", "text")).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        assert_eq!(screen.document().await, Err(DocumentError::NotADocument));
        screen.change_chapter(chapter(2));
        settled(&screen).await;
        assert_eq!(screen.document().await, Err(DocumentError::NotADocument));
        screen.close();
        assert_eq!(screen.document().await, Err(DocumentError::Closed));
    });
}

#[test]
fn a_document_before_the_chapter_opened_is_not_loaded() {
    run(async {
        let rig = rig().await;
        let screen = rig.reader.open(chapter(9), None);
        // Whatever the load finds, the first request comes before it settles or after a failure.
        let answer = screen.document().await;
        assert!(matches!(
            answer,
            Err(DocumentError::NotLoaded | DocumentError::Superseded)
        ));
    });
}

#[test]
fn a_declared_size_over_the_limit_is_refused_before_any_request() {
    run(async {
        let rig = rig().await;
        let documents = DiskDocuments::new(Arc::clone(&rig.http), rig.root.path().join("docs"));
        let request = DocumentRequest {
            source: "/files/huge.pdf".to_owned(),
            format: DocumentFormat::Pdf,
            declared: Some(MAX_DOCUMENT_BYTES + 1),
        };
        assert_eq!(
            documents.fetch(&request).await,
            Err(DocumentFailure::TooLarge)
        );
        assert_eq!(rig.api.request_count("/files/huge.pdf").await, 0);
    });
}

/// Fetches document `number` through the cache and dates the file `number` seconds after the
/// epoch, so the order does not depend on the clock tick.
async fn store(rig: &super::common::Rig, documents: &DiskDocuments, number: usize) -> PathBuf {
    let name = format!("{number}.pdf");
    serve_pdf(rig, &name).await;
    let request = DocumentRequest {
        source: format!("/files/{name}"),
        format: DocumentFormat::Pdf,
        declared: None,
    };
    let file = documents.fetch(&request).await.expect("file");
    let opened = File::options().write(true).open(&file).expect("open");
    let age = Duration::from_secs(u64::try_from(number).expect("number"));
    opened
        .set_modified(UNIX_EPOCH.checked_add(age).expect("time"))
        .expect("time");
    file
}

async fn store_all(rig: &super::common::Rig, documents: &DiskDocuments) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for number in 0..=KEPT_FILES {
        files.push(store(rig, documents, number).await);
    }
    files
}

#[test]
fn the_document_cache_keeps_the_most_recent_files() {
    run(async {
        let rig = rig().await;
        let directory = rig.root.path().join("docs");
        let documents = DiskDocuments::new(Arc::clone(&rig.http), directory.clone());
        let files = store_all(&rig, &documents).await;
        assert_eq!(
            std::fs::read_dir(&directory).expect("dir").count(),
            KEPT_FILES
        );
        assert!(!files[0].exists(), "the oldest left");
        assert!(files[KEPT_FILES].exists());
    });
}
