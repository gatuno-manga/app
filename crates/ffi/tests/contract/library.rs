//! What a guest and a user read: the lists, a book, its chapters of every kind, and the refusals.

use std::collections::BTreeSet;

use gatuno_content::{
    BookType, ChapterContent, ChapterKind, ChapterQuery, Content, ContentError, DocumentFormat,
    IdFilter, ListQuery, Logic, Manifest, Order, OrderBy, Origin, PageImage, Publication,
    PublicationOperator, TextFormat, Unfinished, Wiring,
};
use gatuno_core::{ErrorCode, ServerAddress};
use gatuno_downloads::{HttpListing, Listing, Readiness};
use gatuno_http::{Config, Http};
use gatuno_images::{ImageResource, Pace, PageResource};
use gatuno_testkit::RefusedPort;
use std::sync::Arc;

use crate::app::{App, BOOK, CLOSED, book, chapter, run, signed_in};

const ACTION: &str = "0199bbbb-0000-7000-8000-000000000001";
const DRAMA: &str = "0199bbbb-0000-7000-8000-000000000002";
const ANN: &str = "0199cccc-0000-7000-8000-000000000001";

/// What a 403 is to the app (#946). A guest has no token, so it is believed at once.
const REFUSED: ErrorCode = ErrorCode::NoAccess;

fn guest() -> App {
    App::on("contract-guest")
}

async fn manifest(app: &App, number: u32) -> Manifest {
    let found = app.content.chapter_manifest(&chapter(number)).await;
    let found = found.expect("chapter");
    assert_eq!(found.origin, Origin::Server);
    found.value
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_guest_lists_the_books_and_does_not_see_the_closed_one() {
    run(async {
        let listed = guest().content.books(&ListQuery::default()).await;
        let listed = listed.expect("books");
        assert_eq!(listed.origin, Origin::Server);
        assert_eq!(listed.value.books.len(), 1);
        let found = &listed.value.books[0];
        assert_eq!(found.title, "The open book");
        assert_eq!(listed.value.total, 1);
        // The list has a rendition of the cover, which is the one the app stores.
        let cover = found.cover.as_deref().expect("cover");
        assert!(cover.ends_with("/books/ab/cover-600.webp"), "{cover}");
    });
}

/// Lists the one book of `query` in each of `orders`.
async fn ordered(app: &App, mut query: ListQuery, orders: [OrderBy; 3]) {
    for order_by in orders {
        query.order_by = order_by;
        let found = app.content.books(&query).await.expect("an order");
        assert_eq!(found.value.books.len(), 1);
    }
}

fn pages_of(content: ChapterContent) -> Vec<PageImage> {
    match content {
        ChapterContent::Images { pages } => pages,
        other => panic!("a chapter of images: {other:?}"),
    }
}

fn document_of(content: ChapterContent) -> (DocumentFormat, String) {
    match content {
        ChapterContent::Document { format, url, .. } => (format, url),
        other => panic!("a document: {other:?}"),
    }
}

fn every_filter() -> ListQuery {
    let only = |label: &str| IdFilter {
        ids: vec![label.to_owned()],
        logic: Logic::Any,
    };
    ListQuery {
        limit: 5,
        order_by: OrderBy::Title,
        order: Order::Asc,
        search: Some("open".to_owned()),
        publication: Some(Publication {
            year: 2000,
            operator: PublicationOperator::AtLeast,
        }),
        types: vec![BookType::Manga, BookType::Book],
        sensitive_content: vec!["Safe".to_owned()],
        tags: only(ACTION),
        exclude_tags: only(DRAMA),
        authors: only(ANN),
        ..ListQuery::default()
    }
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_api_takes_every_filter_and_order_of_the_list() {
    run(async {
        let app = guest();
        // The search index of this stack is empty, so what is found with a text is not checked.
        let searched = app.content.books(&every_filter()).await;
        searched.expect("every filter");
        let mut query = every_filter();
        query.search = None;
        let found = app.content.books(&query).await.expect("books").value;
        assert_eq!(found.books.len(), 1);
        let orders = [OrderBy::CreatedAt, OrderBy::UpdatedAt, OrderBy::Publication];
        ordered(&app, query, orders).await;
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_details_of_a_book_have_all_the_book_page_shows() {
    run(async {
        let found = guest().content.book_details(&book(BOOK)).await;
        let found = found.expect("book").value;
        assert_eq!(found.title, "The open book");
        assert_eq!(found.description.as_deref(), Some("A book for the test."));
        assert_eq!(found.publication, Some(2001));
        assert_eq!(found.book_type, Some(BookType::Manga));
        assert_eq!(found.cover_metadata.expect("metadata").width, 900);
        assert!(found.created_at.is_some() && found.updated_at.is_some());
        let relations = found.relations.expect("relations");
        assert_eq!(relations.tags[0].name, "Action");
        assert_eq!(relations.authors[0].name, "Ann Author");
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_book_a_guest_may_not_see_is_refused_and_an_unknown_one_is_not_found() {
    run(async {
        let app = guest();
        let closed = app.content.book_details(&book(CLOSED)).await;
        assert_eq!(closed.err(), Some(ContentError::Failed(REFUSED)));
        let unknown = book("0199aaaa-0000-7000-8000-000000000009");
        let unknown = app.content.book_details(&unknown).await;
        assert_eq!(
            unknown.err(),
            Some(ContentError::Failed(ErrorCode::NotFound))
        );
        let chapter = app.content.chapter_manifest(&chapter(6)).await;
        assert_eq!(chapter.err(), Some(ContentError::Failed(REFUSED)));
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_chapters_come_page_by_page_in_their_order() {
    run(async {
        let app = guest();
        let mut query = ChapterQuery::new(book(BOOK));
        query.limit = 3;
        let first = app.content.chapters(&query).await.expect("first").value;
        query.cursor.clone_from(&first.next_cursor);
        let second = app.content.chapters(&query).await.expect("second").value;
        assert_eq!(second.next_cursor, None);
        let listed = first.chapters.iter().chain(&second.chapters);
        let listed: Vec<_> = listed.map(|each| (each.index, each.kind)).collect();
        let (image, document) = (ChapterKind::Image, ChapterKind::Document);
        let text = ChapterKind::Text;
        let wanted = [
            (1.0, image),
            (2.5, text),
            (3.0, document),
            (4.0, document),
            (5.0, image),
        ];
        assert_eq!(listed, wanted);
        assert_eq!(first.available_languages, ["pt-BR"]);
    });
}

/// The content of `app` with no server to reach, over the same store.
fn offline(app: &App) -> Content {
    let port = RefusedPort::bind().expect("port");
    let server = ServerAddress::new(&port.uri()).expect("address");
    let config = Config::new(Arc::clone(&app.session), Some(server), "device-1");
    Content::build(Wiring {
        database: Arc::clone(&app.database),
        session: Arc::clone(&app.session),
        http: Arc::new(Http::build(config).expect("client")),
        settings: Arc::clone(&app.settings),
    })
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_cursor_the_cache_writes_is_taken_by_the_server() {
    run(async {
        let app = guest();
        app.content.book_details(&book(BOOK)).await.expect("book");
        let mut query = ChapterQuery::new(book(BOOK));
        app.content.chapters(&query).await.expect("saved");
        query.limit = 2;
        let cached = offline(&app).chapters(&query).await.expect("cached");
        query.cursor = cached.value.next_cursor;
        assert!(query.cursor.is_some());
        let next = app.content.chapters(&query).await.expect("server").value;
        let listed: Vec<_> = next.chapters.iter().map(|each| each.index).collect();
        assert_eq!(listed, [3.0, 4.0]);
    });
}

/// The call of the reading history for chapters this device never opened (#132).
#[test]
#[ignore = "needs the api of `just contract-test`"]
fn several_chapters_come_by_their_ids_in_one_request() {
    run(async {
        let app = guest();
        let ids = [chapter(1), chapter(2), chapter(3)];
        let found = app.content.chapters_by_ids(&ids).await.expect("chapters");
        let mut numbers: Vec<_> = found.iter().map(|each| each.index).collect();
        numbers.sort_by(f64::total_cmp);
        assert_eq!(numbers, [1.0, 2.5, 3.0]);
        assert!(found.iter().all(|each| each.book_id == book(BOOK)));
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_chapter_of_images_has_its_pages_and_their_files_load() {
    run(async {
        let app = guest();
        let found = manifest(&app, 1).await;
        let next = found.chapter.neighbours.expect("neighbours").next;
        assert_eq!(next, Some(chapter(2)));
        let pages = pages_of(found.content);
        assert_eq!(pages.len(), 3);
        let metadata = pages[0].metadata.as_ref().expect("metadata");
        assert_eq!((metadata.width, metadata.height), (800, 1200));
        let page = app.images.page(PageResource {
            resource_id: "contract-page".to_owned(),
            source: pages[0].url.clone(),
            pace: Pace::Free,
        });
        let file = std::fs::read(page.await.expect("page")).expect("file");
        assert_eq!(u64::try_from(file.len()).ok(), metadata.size_bytes);
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_chapter_of_text_and_one_still_scraped_are_read() {
    run(async {
        let app = guest();
        let text = manifest(&app, 2).await;
        assert!((text.chapter.index - 2.5).abs() < f64::EPSILON);
        let written = ChapterContent::Text {
            format: TextFormat::Markdown,
            content: "# Hello

A *text* chapter."
                .to_owned(),
        };
        assert_eq!(text.content, written);
        let waiting = manifest(&app, 5).await.content;
        assert_eq!(waiting, ChapterContent::NotReady(Unfinished::Processing));
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_document_has_its_format_and_address() {
    run(async {
        let app = guest();
        let pdf = document_of(manifest(&app, 3).await.content);
        let epub = document_of(manifest(&app, 4).await.content);
        assert_eq!((pdf.0, epub.0), (DocumentFormat::Pdf, DocumentFormat::Epub));
        assert!(pdf.1.ends_with("/books/ab/book.pdf"), "{}", pdf.1);
        assert!(epub.1.ends_with("/books/ab/book.epub"), "{}", epub.1);
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_tags_and_the_authors_are_listed_for_the_filters() {
    run(async {
        let app = guest();
        let tags = app.content.tags().await.expect("tags").value;
        let names: BTreeSet<_> = tags.iter().map(|tag| tag.name.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["Action", "Drama"]));
        let authors = app.content.authors().await.expect("authors").value;
        assert_eq!(authors[0].name, "Ann Author");
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_cover_of_a_book_loads_from_the_storage() {
    run(async {
        let app = guest();
        let listed = app.content.books(&ListQuery::default()).await;
        let source = listed.expect("books").value.books[0].cover.clone();
        let cover = app.images.path(ImageResource::Cover {
            book_id: book(BOOK),
            source: source.expect("cover"),
        });
        let file = std::fs::read(cover.await.expect("cover")).expect("file");
        assert_eq!(file.get(8..12), Some(b"WEBP".as_slice()));
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_chapters_of_many_books_come_in_one_graphql_answer() {
    run(async {
        let app = signed_in().await;
        let listing = HttpListing::new(Arc::clone(&app.http));
        let listed = listing.list(&[book(BOOK)]).await.expect("listing");
        let chapters = &listed.get(&book(BOOK)).expect("the book");
        assert_eq!(chapters.len(), 5);
        let waiting = chapters.iter().find(|each| each.chapter == chapter(5));
        assert_eq!(waiting.expect("listed").readiness, Readiness::Pending);
        // What the automatic download of one language reads (#1044).
        assert!(
            chapters
                .iter()
                .all(|each| each.language.as_deref() == Some("pt-BR"))
        );
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_signed_in_user_reads_the_same_book() {
    run(async {
        let app = signed_in().await;
        let listed = app.content.books(&ListQuery::default()).await;
        assert_eq!(listed.expect("books").value.books.len(), 1);
        app.content.book_details(&book(BOOK)).await.expect("book");
        manifest(app, 1).await;
    });
}
