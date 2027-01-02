//! Downloads from the storage of the api: whole chapters through the engine, and a file that is
//! cut and then goes on from its bytes.

use std::sync::Arc;
use std::time::Duration;

use gatuno_content::{ChapterContent, ChapterQuery, StoredCovers};
use gatuno_downloads::{
    Asked, Body, ByteCount, Coding, Downloads, Drained, Engine, FileName, HttpNetwork, Incoming,
    Network, Portion, Request, Saved, Selection, State, TransferWiring, Version, Wiring,
};

use crate::app::{App, BOOK, book, chapter, run};

const WAIT: Duration = Duration::from_secs(10);
/// The files of the seed: eight or four bytes of a header and 600 000 of noise.
const PDF_LENGTH: u64 = 600_009;

fn engine_of(app: &App) -> (Arc<Downloads>, Engine) {
    let directory = app.directory.path().join("downloads");
    let covers = StoredCovers::new(Arc::clone(&app.database), Arc::clone(&app.images));
    let downloads = Arc::new(Downloads::build(Wiring {
        database: Arc::clone(&app.database),
        content: Arc::clone(&app.content),
        covers: Arc::new(covers),
        directory: directory.clone(),
        session: Arc::clone(&app.session),
    }));
    let engine = Engine::build(
        Arc::clone(&downloads),
        TransferWiring {
            content: Arc::clone(&app.content),
            http: Arc::clone(&app.http),
            session: Arc::clone(&app.session),
            directory,
            settings: Arc::clone(&app.settings),
            device: Arc::clone(&app.device),
        },
    );
    (downloads, engine)
}

fn sizes_in(app: &App, number: u32) -> Vec<u64> {
    let directory = app.directory.path().join("downloads");
    let files = directory.join(chapter(number).as_str());
    let pages = std::fs::read_dir(files.join("pages"));
    let found = std::fs::read_dir(files).into_iter().chain(pages).flatten();
    let found = found.filter_map(|entry| entry.ok()?.metadata().ok());
    let mut sizes: Vec<_> = found
        .filter(std::fs::Metadata::is_file)
        .map(|each| each.len())
        .collect();
    sizes.sort_unstable();
    sizes
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_chapter_of_each_kind_is_downloaded() {
    run(async {
        let app = App::on("contract-downloads");
        let listed = ChapterQuery::new(book(BOOK));
        app.content.book_details(&book(BOOK)).await.expect("book");
        app.content.chapters(&listed).await.expect("chapters");
        let (downloads, engine) = engine_of(&app);
        let chapters = Selection::Chapters([1, 2, 3, 4].map(chapter).into());
        downloads
            .apply(Request::Download, &chapters)
            .await
            .expect("queued");
        let ended = tokio::time::timeout(Duration::from_secs(60), engine.drain()).await;
        assert_eq!(ended.expect("in time").expect("drained").how, Drained::Idle);
        let states = [1, 2, 3, 4].map(|number| downloads.state(&chapter(number)).expect("state"));
        assert_eq!(states, [Some(State::Done); 4]);
        assert_eq!(sizes_in(&app, 1).len(), 3);
        assert_eq!(sizes_in(&app, 3), [PDF_LENGTH]);
    });
}

async fn pdf(app: &App) -> String {
    let found = app.content.chapter_manifest(&chapter(3)).await;
    match found.expect("chapter").value.content {
        ChapterContent::Document { url, .. } => url,
        other => panic!("a document: {other:?}"),
    }
}

/// The bytes of a body, up to at least `wanted` of them.
async fn bytes_of(mut body: Box<dyn Body>, wanted: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < wanted
        && let Some(chunk) = body.next().await.expect("chunk")
    {
        bytes.extend(chunk);
    }
    bytes
}

fn length_of(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).expect("a length")
}

async fn opened(network: &HttpNetwork, url: &str, saved: Option<&Saved>) -> Incoming {
    let answer = network.open(Asked { url, saved }, WAIT).await;
    answer.expect("the file")
}

/// The first part of the file, as a download that was cut leaves it, and its bytes.
async fn cut(network: &HttpNetwork, url: &str) -> (Saved, Vec<u8>) {
    let first = opened(network, url, None).await;
    assert_eq!(first.head.coding, Coding::Identity);
    assert_eq!(first.head.media.as_deref(), Some("application/pdf"));
    let version = Version {
        name: FileName::new("document.pdf").expect("name"),
        url: url.to_owned(),
        validator: first.head.validator.expect("the storage names the version"),
        total: first.head.declared.expect("the storage says the length"),
    };
    let start = bytes_of(first.body, 1).await;
    let length = ByteCount::new(length_of(&start));
    (Saved { version, length }, start)
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_file_that_was_cut_goes_on_from_its_bytes() {
    run(async {
        let app = App::on("contract-downloads");
        let (network, url) = (HttpNetwork::new(Arc::clone(&app.http)), pdf(&app).await);
        let (saved, start) = cut(&network, &url).await;
        assert!(length_of(&start) < PDF_LENGTH, "the cut came after the end");
        let rest = opened(&network, &url, Some(&saved)).await;
        assert!(
            matches!(rest.head.portion, Portion::Span(_)),
            "{:?}",
            rest.head
        );
        let together = [start, bytes_of(rest.body, usize::MAX).await].concat();
        let again = opened(&network, &url, None).await;
        assert_eq!(length_of(&together), PDF_LENGTH);
        assert!(
            together == bytes_of(again.body, usize::MAX).await,
            "the same bytes"
        );
    });
}
