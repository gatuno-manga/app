//! One cover file per book, at most 600 px wide (`BOOK-C26`, #947): which rendition a list
//! answer stores, what a details answer does to it, and how often the real `gatuno-images`
//! downloads a cover on the way through the screens.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::{Book, COVER_WIDTH, Content, Covers, ListQuery};
use gatuno_images::{Directories, ImageResource, Images};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on};
use serde_json::{Value, json};

use common::{
    AKIRA, book_id, closed_port, details_json, fixture, get, page_json, parts, requests, serve,
    server, settings, taken,
};

/// The widths the api makes, as `COVER_VARIANT_WIDTHS` has them.
const WIDTHS: [u32; 4] = [600, 300, 150, 75];

/// The first bytes of a PNG file.
const PNG: [u8; 16] = [
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
];

/// A cover on the server: the name of its file, the size of the original and the widths made.
#[derive(Debug, Clone, Copy)]
struct Cover<'spec> {
    name: &'spec str,
    size: (u32, u32),
    widths: &'spec [u32],
}

/// A cover of 1200 x 1600 with every rendition.
const FIRST: Cover<'static> = Cover {
    name: "first",
    size: (1200, 1600),
    widths: &WIDTHS,
};

/// The cover that replaces it.
const SECOND: Cover<'static> = Cover {
    name: "second",
    ..FIRST
};

/// The size of the rendition of `width` of a cover of three by four.
const fn sized(width: u32) -> (u32, u32) {
    (width, width.saturating_mul(4).div_euclid(3))
}

impl Cover<'_> {
    /// The path of the file of `width`, or of the original.
    fn path(&self, width: Option<u32>) -> String {
        let name = self.name;
        width.map_or_else(
            || format!("/covers/{name}.webp"),
            |width| format!("/covers/{name}_w{width}.webp"),
        )
    }

    /// The `ImageMetadata` of the file of `width`, or of the original.
    fn metadata(&self, width: Option<u32>) -> Value {
        let (width, height) = width.map_or(self.size, sized);
        json!({"width": width, "height": height, "sizeBytes": 1234,
               "mimeType": "image/webp", "blurHash": "LEHV6n"})
    }

    /// The book of a list answer, as `BookQueryService.toListItems` makes it: `cover` is the
    /// smallest rendition of 300 px or more, else the original.
    fn listed(&self, server: &str) -> Value {
        let shown = self
            .widths
            .iter()
            .copied()
            .filter(|each| *each >= 300)
            .min();
        let each = |width: &u32| json!({"width": width, "url": format!("{server}{}", self.path(Some(*width)))});
        let mut book = self.book(server, shown);
        book["coverVariants"] = self.widths.iter().map(each).collect();
        book
    }

    /// The book of a details answer: the original and no renditions.
    fn detailed(&self, server: &str) -> Value {
        self.book(server, None)
    }

    fn book(&self, server: &str, shown: Option<u32>) -> Value {
        let mut book = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
        book["cover"] = json!(format!("{server}{}", self.path(shown)));
        book["coverMetadata"] = self.metadata(shown);
        book
    }
}

/// A book as the api sends it when it has no cover: `resolveUrl(null)` is an empty text. Only a
/// list answer has `coverVariants`, which the details ignore.
fn coverless() -> Value {
    with(fixture(AKIRA, "Akira", ("manga", 1988, &[])), |book| {
        book["cover"] = json!("");
        book["coverMetadata"] = Value::Null;
        book["coverVariants"] = json!([]);
    })
}

/// `book` after `change`.
fn with(mut book: Value, change: impl FnOnce(&mut Value)) -> Value {
    change(&mut book);
    book
}

/// One start of the app over the store and a cover directory.
struct App {
    content: Content,
    covers: Covers,
    images: Images,
}

fn app(root: &Path, server: &str, database: &Arc<Database>) -> App {
    let (session, http) = parts(server);
    let directories = Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    };
    let build = || Images::build(directories.clone(), Arc::clone(database), Arc::clone(&http));
    App {
        images: build(),
        covers: Covers::build(Arc::clone(database), Arc::new(build())),
        content: Content::build(gatuno_content::Wiring {
            database: Arc::clone(database),
            session,
            http: Arc::clone(&http),
            settings: settings(gatuno_content::SensitiveContent::Shown),
        }),
    }
}

fn both_sets() -> Arc<Database> {
    let sets = [Images::set(), Content::set()];
    Arc::new(gatuno_testkit::in_memory_store(&sets).expect("store"))
}

impl App {
    async fn list(&self) -> Book {
        let answer = self.content.books(&ListQuery::default()).await;
        answer.expect("list").value.books.remove(0)
    }

    async fn details(&self) -> Book {
        let answer = self.content.book_details(&book_id(AKIRA)).await;
        answer.expect("details").value
    }

    fn stored(&self) -> Book {
        let found = self.content.book(&book_id(AKIRA));
        found.expect("read").expect("book")
    }

    /// Shows the cover of `book`, as every screen does: the file the store answers.
    async fn show(&self, book: &Book) -> Vec<u8> {
        let cover = ImageResource::Cover {
            book_id: book.book_id.clone(),
            source: book.cover.clone().expect("cover"),
        };
        let file = self.images.path(cover).await.expect("file");
        std::fs::read(file).expect("bytes")
    }

    async fn open(&self, screen: Screen) -> Book {
        match screen {
            Screen::List => self.list().await,
            Screen::Details => self.details().await,
        }
    }

    /// Opens the list or the details and shows the cover.
    async fn visit(&self, screen: Screen) -> Book {
        let book = self.open(screen).await;
        self.show(&book).await;
        book
    }
}

#[derive(Debug, Clone, Copy)]
enum Screen {
    List,
    Details,
}

/// Makes the server answer with `listed` and `detailed` from now on.
async fn answer(api: &HttpMock, (listed, detailed): (&Value, &Value)) {
    let list = page_json(std::slice::from_ref(listed), 1);
    serve(api, get("/books"), taken(&list)).await;
    let details = details_json(detailed);
    serve(api, get(&format!("/books/{AKIRA}")), taken(&details)).await;
}

/// The bytes of the file at `path`: an image that says which one it is.
fn bytes(path: &str) -> Vec<u8> {
    [&PNG, path.as_bytes()].concat()
}

/// Puts the files of `cover` and the book that has it on the server.
async fn publish(api: &HttpMock, cover: Cover<'_>) {
    for path in files(cover) {
        let image = ResponseTemplate::new(200)
            .insert_header("content-type", "image/png")
            .set_body_bytes(bytes(&path));
        serve(api, get(&path), image).await;
    }
    let uri = api.uri();
    answer(api, (&cover.listed(&uri), &cover.detailed(&uri))).await;
}

/// The paths of the files of `cover`: its renditions, the widest first, then the original.
fn files(cover: Cover<'_>) -> Vec<String> {
    let widths = cover.widths.iter().copied().map(Some);
    widths
        .chain([None])
        .map(|width| cover.path(width))
        .collect()
}

/// How often each file of `cover` was downloaded, in the order of [`files`].
async fn downloads(api: &HttpMock, cover: Cover<'_>) -> Vec<usize> {
    let mut counts = Vec::new();
    for path in files(cover) {
        counts.push(requests(api, &path).await.len());
    }
    counts
}

/// The downloads of a cover whose 600 px file was downloaded once and nothing else.
const ONCE: [usize; 5] = [1, 0, 0, 0, 0];

/// The path and the size that are stored of the cover of `book`.
fn file_of(book: &Book, server: &str) -> (String, Option<(u32, u32)>) {
    let url = book.cover.clone().expect("cover");
    let path = url.strip_prefix(server).expect("path").to_owned();
    let metadata = book.cover_metadata.as_ref();
    (path, metadata.map(|each| (each.width, each.height)))
}

/// The cover that is stored from a list answer with `listed`.
fn stored_of(listed: impl FnOnce(&str) -> Value) -> (String, Option<(u32, u32)>, Book) {
    block_on(async {
        let api = server().await;
        answer(&api, (&listed(&api.uri()), &Value::Null)).await;
        let root = tempfile::tempdir().expect("dir");
        let app = app(root.path(), &api.uri(), &both_sets());
        let answered = app.list().await;
        let stored = app.stored();
        assert_eq!(answered.cover, stored.cover);
        assert_eq!(answered.cover_metadata, stored.cover_metadata);
        let (path, size) = file_of(&stored, &api.uri());
        (path, size, stored)
    })
    .expect("runtime")
}

/// Every subset of the widths, in the order the api sends them.
fn subsets() -> Vec<Vec<u32>> {
    let chosen = |mask: u32| {
        let each = WIDTHS.iter().enumerate();
        each.filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, width)| *width)
            .collect()
    };
    (0..16).map(chosen).collect()
}

/// The path and the size stored of a cover that has the renditions of `widths` only.
fn stored_with(widths: &[u32]) -> (String, Option<(u32, u32)>) {
    let cover = Cover { widths, ..FIRST };
    let (path, size, _) = stored_of(|uri| cover.listed(uri));
    (path, size)
}

#[test]
fn of_every_subset_of_widths_the_widest_file_is_stored_with_its_own_size() {
    assert_eq!(COVER_WIDTH, 600);
    for widths in subsets() {
        let widest = widths.iter().copied().max();
        let expected = (FIRST.path(widest), widest.map_or(FIRST.size, sized));
        let (path, size) = stored_with(&widths);
        assert_eq!((path, size.expect("size")), expected, "{widths:?}");
    }
}

#[test]
fn an_original_of_at_most_600_px_is_stored_when_its_renditions_are_narrower() {
    // The api makes no rendition of 300 px of this one, so `cover` is the original.
    let small = Cover {
        size: (290, 387),
        widths: &[150, 75],
        ..FIRST
    };
    let (path, size, _) = stored_of(|uri| small.listed(uri));
    assert_eq!((path, size), (small.path(None), Some((290, 387))));
}

#[test]
fn a_rendition_with_the_metadata_of_the_original_is_stored_with_its_own_size() {
    // `listVariant.metadata || cover.metadata` of the api: `cover` is the 300 px file.
    let middle = Cover {
        size: (450, 600),
        widths: &[300, 150, 75],
        ..FIRST
    };
    let original = middle.metadata(None);
    let (path, size, _) =
        stored_of(|uri| with(middle.listed(uri), |book| book["coverMetadata"] = original));
    assert_eq!((path, size), (middle.path(Some(300)), Some((300, 400))));
}

#[test]
fn the_order_of_the_renditions_does_not_matter_and_a_wider_one_is_not_taken() {
    let (path, size, _) = stored_of(|uri| {
        let mut book = FIRST.listed(uri);
        let widths = [75, 600, 1200, 300];
        let each = |width: &u32| json!({"width": width, "url": format!("{uri}/{width}.webp")});
        book["coverVariants"] = widths.iter().map(each).collect();
        book
    });
    assert_eq!((path.as_str(), size), ("/600.webp", Some((600, 800))));
}

/// `book` with this `coverVariants`, or without the field.
fn offering(mut book: Value, renditions: Option<Value>) -> Value {
    if let Some(renditions) = renditions {
        book["coverVariants"] = renditions;
    }
    book
}

/// What a list answer without a usable `coverVariants` stores.
fn stored_without(renditions: Option<Value>) -> (String, Option<(u32, u32)>, Option<u64>) {
    let (path, size, stored) = stored_of(|uri| offering(FIRST.detailed(uri), renditions));
    let bytes = stored.cover_metadata.and_then(|each| each.size_bytes);
    (path, size, bytes)
}

#[test]
fn a_server_that_sends_no_renditions_gives_its_cover() {
    let expected = (FIRST.path(None), Some((1200, 1600)), Some(1234));
    for renditions in [None, Some(Value::Null), Some(json!([]))] {
        assert_eq!(stored_without(renditions), expected);
    }
}

#[test]
fn the_size_of_a_rendition_is_of_its_own_file_and_what_describes_the_picture_stays() {
    // `coverMetadata` is of the 300 px file, 427 high; at 600 px the picture is 854 high.
    let (_, size, stored) = stored_of(|uri| {
        let mut book = FIRST.listed(uri);
        book["coverMetadata"]["height"] = json!(427);
        book
    });
    assert_eq!(size, Some((600, 854)));
    let metadata = stored.cover_metadata.expect("metadata");
    assert_eq!((metadata.size_bytes, metadata.mime_type), (None, None));
    assert_eq!(metadata.blur_hash.as_deref(), Some("LEHV6n"));
}

/// The path and the size stored of a cover whose list answer has this `coverMetadata`.
fn stored_described(metadata: &Value) -> (String, Option<(u32, u32)>) {
    let listed = |book: &mut Value| book["coverMetadata"] = metadata.clone();
    let (path, size, _) = stored_of(|uri| with(FIRST.listed(uri), listed));
    (path, size)
}

#[test]
fn metadata_with_no_width_or_none_gives_a_cover_of_unknown_size() {
    for metadata in [Value::Null, json!({"width": 0, "height": 0})] {
        let stored = stored_described(&metadata);
        assert_eq!(stored, (FIRST.path(Some(600)), None));
    }
}

/// Shows the cover on each of `screens` in turn: how often each of its files was downloaded.
async fn visit_all(screens: &[Screen]) -> Vec<usize> {
    let api = server().await;
    publish(&api, FIRST).await;
    let root = tempfile::tempdir().expect("dir");
    let app = app(root.path(), &api.uri(), &both_sets());
    for screen in screens {
        app.visit(*screen).await;
    }
    downloads(&api, FIRST).await
}

fn downloads_of(screens: &[Screen]) -> Vec<usize> {
    block_on(visit_all(screens)).expect("runtime")
}

#[test]
fn a_list_the_details_and_the_list_again_download_the_cover_once() {
    use Screen::{Details, List};
    assert_eq!(downloads_of(&[List, Details, List]), ONCE);
    assert_eq!(downloads_of(&[List, List, Details]), ONCE);
}

#[test]
fn a_book_opened_directly_shows_the_original_until_the_first_list() {
    use Screen::{Details, List};
    assert_eq!(downloads_of(&[Details, Details]), [0, 0, 0, 0, 1]);
    assert_eq!(downloads_of(&[Details, List, List]), [1, 0, 0, 0, 1]);
    assert_eq!(downloads_of(&[Details, List, Details]), [1, 0, 0, 0, 1]);
}

#[test]
fn the_details_answer_has_the_stored_file_and_its_size() {
    block_on(async {
        let api = server().await;
        publish(&api, FIRST).await;
        let root = tempfile::tempdir().expect("dir");
        let app = app(root.path(), &api.uri(), &both_sets());
        app.list().await;
        let details = app.details().await;
        let expected = (FIRST.path(Some(600)), Some((600, 800)));
        assert_eq!(file_of(&details, &api.uri()), expected);
        assert_eq!(details, app.stored());
    })
    .expect("runtime");
}

#[test]
fn a_cover_that_changed_on_the_server_arrives_with_the_next_list() {
    block_on(async {
        let api = server().await;
        publish(&api, FIRST).await;
        let root = tempfile::tempdir().expect("dir");
        let app = app(root.path(), &api.uri(), &both_sets());
        app.visit(Screen::List).await;
        api.reset().await.expect("reset");
        publish(&api, SECOND).await;
        let kept = app.visit(Screen::Details).await;
        assert_eq!(file_of(&kept, &api.uri()).0, FIRST.path(Some(600)));
        let new = app.visit(Screen::List).await;
        assert_eq!(app.show(&new).await, bytes(&SECOND.path(Some(600))));
        app.visit(Screen::Details).await;
        assert_eq!(downloads(&api, SECOND).await, ONCE);
        assert_eq!(downloads(&api, FIRST).await, [0; 5]);
    })
    .expect("runtime");
}

#[test]
fn a_cover_that_is_not_processed_yet_replaces_the_rendition_of_the_one_before() {
    block_on(async {
        let api = server().await;
        publish(&api, FIRST).await;
        let root = tempfile::tempdir().expect("dir");
        let app = app(root.path(), &api.uri(), &both_sets());
        app.visit(Screen::List).await;
        api.reset().await.expect("reset");
        let raw = Cover {
            widths: &[],
            ..SECOND
        };
        publish(&api, raw).await;
        app.visit(Screen::List).await;
        assert_eq!(
            file_of(&app.stored(), &api.uri()),
            (SECOND.path(None), Some((1200, 1600)))
        );
    })
    .expect("runtime");
}

/// The cover a screen has, and the one that is stored, after an answer with none for a book that
/// had one.
async fn after_no_cover(screen: Screen) -> [Option<String>; 2] {
    let api = server().await;
    publish(&api, FIRST).await;
    let root = tempfile::tempdir().expect("dir");
    let app = app(root.path(), &api.uri(), &both_sets());
    app.list().await;
    api.reset().await.expect("reset");
    answer(&api, (&coverless(), &coverless())).await;
    let answered = app.open(screen).await;
    [answered.cover, app.stored().cover]
}

#[test]
fn an_answer_with_no_cover_removes_the_stored_one() {
    for screen in [Screen::List, Screen::Details] {
        let covers = block_on(after_no_cover(screen)).expect("runtime");
        assert_eq!(covers, [None, None]);
    }
}

/// Leaves the row as a build before #947 stored a book with no cover.
fn empty_cover(database: &Database) {
    let connection = database.connection();
    let changed = connection.execute("UPDATE content_books SET cover = ''", []);
    drop(connection);
    assert_eq!(changed.expect("update"), 1);
}

#[test]
fn an_empty_cover_that_an_earlier_build_stored_is_not_kept() {
    block_on(async {
        let api = server().await;
        publish(&api, FIRST).await;
        let root = tempfile::tempdir().expect("dir");
        let database = both_sets();
        let app = app(root.path(), &api.uri(), &database);
        app.list().await;
        empty_cover(&database);
        let details = app.details().await;
        let expected = (FIRST.path(None), Some((1200, 1600)));
        assert_eq!(file_of(&details, &api.uri()), expected);
        assert_eq!(details, app.stored());
    })
    .expect("runtime");
}

#[test]
fn offline_a_pinned_cover_answers_for_the_new_source_with_the_file_it_has() {
    block_on(async {
        let api = server().await;
        publish(&api, FIRST).await;
        let root = tempfile::tempdir().expect("dir");
        let database = both_sets();
        let online = app(root.path(), &api.uri(), &database);
        // The book was opened directly and downloaded: its file is the original.
        online.visit(Screen::Details).await;
        online.covers.pin(&book_id(AKIRA), "download").expect("pin");
        // A list named the 600 px file, and the server went before it was shown.
        online.list().await;
        api.reset().await.expect("reset");
        let offline = app(root.path(), &closed_port(), &database);
        let book = offline.details().await;
        assert_eq!(file_of(&book, &api.uri()).0, FIRST.path(Some(600)));
        assert_eq!(offline.show(&book).await, bytes(&FIRST.path(None)));
        assert_eq!(offline.covers.clear_unreferenced(None), Ok(0));
        assert_eq!(offline.show(&book).await, bytes(&FIRST.path(None)));
    })
    .expect("runtime");
}
