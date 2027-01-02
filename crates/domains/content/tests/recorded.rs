//! The four answers the api sends bare, as a real api v2.7.0 sent them (#989), read bare and in the
//! envelope the api puts around other answers.
//!
//! The answers are the ones every fixture starts from: see `gatuno_testkit::recorded`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{ChapterContent, Content};
use gatuno_core::{BookId, ChapterId};
use gatuno_testkit::{HttpMock, block_on, recorded};
use serde_json::{Value, json};

use common::{get, serve, server, started, store, taken};

const BOOK: &str = "0199aaaa-0000-7000-8000-000000000001";
const CHAPTER: &str = "01991111-0000-7000-8000-000000000001";
const NEXT: &str = "01991111-0000-7000-8000-000000000002";

/// A recorded answer in its two forms.
fn forms(name: &str) -> [Value; 2] {
    let bare = recorded(name).expect("recorded");
    let enveloped = json!({"data": bare, "meta": null, "links": null});
    [bare, enveloped]
}

async fn answering(route: &str, body: &Value) -> (HttpMock, Content) {
    let api = server().await;
    serve(&api, get(route), taken(body)).await;
    let content = started(&api.uri(), &store());
    (api, content)
}

/// Runs `check` on a device whose server answers `route` with the recorded answer `name`, in each form.
fn in_both_forms((route, name): (&str, &str), check: impl AsyncFn(Content)) {
    let [bare, enveloped] = forms(name);
    let both = async {
        let (_api, content) = answering(route, &bare).await;
        check(content).await;
        let (_api, content) = answering(route, &enveloped).await;
        check(content).await;
    };
    block_on(both).expect("runtime");
}

#[test]
fn the_tags_are_read_in_both_forms() {
    let answer = ("/tags", "tags");
    in_both_forms(answer, async |content| {
        let tags = content.tags().await.expect("tags").value;
        let names: Vec<_> = tags.iter().map(|tag| tag.name.as_str()).collect();
        assert_eq!(names, ["Action", "Drama"]);
    });
}

#[test]
fn the_authors_are_read_in_both_forms() {
    let answer = ("/authors", "authors");
    in_both_forms(answer, async |content| {
        let authors = content.authors().await.expect("authors").value;
        assert_eq!(authors.len(), 1);
        assert_eq!(authors[0].name, "Ann Author");
    });
}

#[test]
fn the_details_of_a_book_are_read_in_both_forms() {
    let route = format!("/books/{BOOK}");
    let answer = (route.as_str(), "book");
    in_both_forms(answer, async |content| {
        let book = content.book_details(&BookId::new(BOOK).expect("id")).await;
        let book = book.expect("book").value;
        assert_eq!(book.title, "The open book");
        assert_eq!(book.publication, Some(2001));
        assert_eq!(book.original_language.as_deref(), Some("ja"));
        assert_eq!(book.total_chapters, Some(5));
        assert!(book.relations.is_some());
    });
}

fn urls(content: ChapterContent) -> Vec<String> {
    match content {
        ChapterContent::Images { pages } => pages.into_iter().map(|page| page.url).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_chapter_is_read_in_both_forms_with_its_index_as_text() {
    let route = format!("/chapters/{CHAPTER}");
    let answer = (route.as_str(), "chapter-images");
    in_both_forms(answer, async |content| {
        let asked = ChapterId::new(CHAPTER).expect("id");
        let manifest = content.chapter_manifest(&asked).await.expect("chapter");
        let manifest = manifest.value;
        assert!((manifest.chapter.index - 1.0).abs() < f64::EPSILON);
        let next = manifest.chapter.neighbours.expect("neighbours").next;
        assert_eq!(next, ChapterId::new(NEXT).ok());
        let pages =
            ["one", "two"].map(|name| format!("http://storage.example/books/ab/{name}.webp"));
        assert_eq!(urls(manifest.content), pages);
    });
}
