//! A list in two languages over several pages (#1033).
//!
//! The cursor of the server names the index, the language and the id of its last chapter, so a
//! page can end between the two languages of an index and nothing is lost: what follows from the
//! places of the chapters holds across pages.
//!
//! No chapter route is served, so the next chapter can only follow from the list.

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{Details, Paging, Primary};
use gatuno_content::Order;
use gatuno_core::ChapterId;
use gatuno_testkit::wiremock::matchers::{method, path, query_param, query_param_is_missing};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{recorded_first, recorded_with};
use serde_json::{Value, json};

use super::common::{
    AKIRA, Rig, acting, akira, chapter, details_where, ids, loaded, paged, rig_signed_in, run,
    same, save,
};

/// Chapters `index` in English and in Portuguese.
const fn english(index: u32) -> u32 {
    index.saturating_mul(10).saturating_add(1)
}

const fn portuguese(index: u32) -> u32 {
    index.saturating_mul(10).saturating_add(2)
}

fn item(number: u32) -> Value {
    let language = if number % 10 == 1 { "en" } else { "pt-BR" };
    recorded_first(
        "chapters",
        &json!({"id": chapter(number).as_str(), "title": format!("Chapter {number}"),
           "index": number / 10, "languageCode": language, "contentType": "image",
           "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

/// The body of a page, with the cursor `next` when another one follows.
fn page_body(numbers: &[u32], next: Option<&str>) -> Value {
    let items: Vec<Value> = numbers.iter().map(|&each| item(each)).collect();
    recorded_with(
        "chapters",
        &json!({"data": items, "nextCursor": next, "hasNextPage": next.is_some(),
           "availableLanguages": ["en", "pt-BR"]}),
    )
    .expect("recorded")
}

/// Serves `pages` in `order`, each by the cursor the one before it names.
async fn serve_pages(rig: &Rig, order: &str, pages: &[&[u32]]) {
    let mut cursor: Option<String> = None;
    for (place, numbers) in pages.iter().enumerate() {
        let after = place.saturating_add(1);
        let next = (after < pages.len()).then(|| format!("{order}{after}"));
        let answer = ResponseTemplate::new(200)
            .insert_header("connection", "close")
            .set_body_json(page_body(numbers, next.as_deref()));
        let asked = Mock::given(method("GET"))
            .and(path(format!("/books/{AKIRA}/chapters")))
            .and(query_param("order", order));
        let asked = match cursor {
            None => asked.and(query_param_is_missing("cursor")),
            Some(held) => asked.and(query_param("cursor", held)),
        };
        let mock = asked.respond_with(answer).with_priority(1);
        mock.mount(rig.api.server()).await;
        cursor = next;
    }
}

const ASCENDING: [&[u32]; 3] = [
    &[english(1), portuguese(1), english(2)],
    &[portuguese(2), english(3)],
    &[portuguese(3), english(4)],
];
const DESCENDING: [&[u32]; 3] = [
    &[english(4), portuguese(3), english(3)],
    &[portuguese(2), english(2)],
    &[portuguese(1), english(1)],
];

fn chapters(numbers: &[u32]) -> Vec<ChapterId> {
    numbers.iter().map(|&each| chapter(each)).collect()
}

fn next(number: u32) -> Primary {
    Primary::Continue {
        chapter: chapter(number),
        page: 0,
    }
}

/// Loads the pages after the first, to the end of the list.
async fn to_the_end(screen: &Screen) -> Details {
    loaded(screen).await;
    screen.load_more();
    details_where(screen, |details| {
        details.paging == Paging::More && details.chapters.len() == 5
    })
    .await;
    screen.load_more();
    details_where(screen, paged(Paging::End)).await
}

/// A server with the list in both orders, and `portuguese(2)` read to its last page.
async fn two_languages() -> Rig {
    let rig = rig_signed_in().await;
    serve_pages(&rig, "ASC", &ASCENDING).await;
    serve_pages(&rig, "DESC", &DESCENDING).await;
    save(&rig, portuguese(2), (9, 10));
    rig
}

#[test]
fn the_next_chapter_follows_across_ascending_pages() {
    run(ascending_run());
}

async fn ascending_run() {
    let rig = two_languages().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.load_more();
    // The second page holds the chapter read, and the third the one after it in its language.
    details_where(&screen, |details| {
        details.paging == Paging::More && details.chapters.len() == 5
    })
    .await;
    screen.load_more();
    let whole = details_where(&screen, acting(next(portuguese(3)))).await;
    let all = ASCENDING.concat();
    same(ids(&whole), chapters(&all));
}

#[test]
fn the_next_chapter_follows_across_descending_pages() {
    run(descending_run());
}

async fn descending_run() {
    let rig = two_languages().await;
    let screen = rig.details.open(akira());
    screen.set_order(Order::Desc);
    details_where(&screen, |details| {
        details.order == Order::Desc && details.paging == Paging::More
    })
    .await;
    let whole = to_the_end(&screen).await;
    let all = DESCENDING.concat();
    same(ids(&whole), chapters(&all));
    details_where(&screen, acting(next(portuguese(3)))).await;
}

#[test]
fn a_whole_list_in_two_languages_says_which_picked_chapters_are_gone() {
    run(selection_run());
}

async fn selection_run() {
    let rig = two_languages().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let owner = screen.selection_owner();
    // A chapter the book does not have: only a list known to be whole can say it is gone.
    screen.restore_selection(owner.as_ref(), chapters(&[portuguese(9)]));
    details_where(&screen, |details| details.shelf.selected.is_some()).await;
    to_the_end(&screen).await;
    details_where(&screen, |details| details.shelf.selected.is_none()).await;
}

/// After the first page the server removed `portuguese(2)` and moved `english(1)` past the
/// cursor, so the second page repeats it.
const MOVED: [&[u32]; 3] = [
    &[english(1), portuguese(1), english(2)],
    &[english(1), english(3)],
    &[portuguese(3), english(4)],
];

/// A server whose list changes after its first page, and `portuguese(1)` read to its last page.
async fn changing() -> Rig {
    let rig = rig_signed_in().await;
    serve_pages(&rig, "ASC", &MOVED).await;
    save(&rig, portuguese(1), (9, 10));
    rig
}

#[test]
fn a_list_that_changed_between_two_pages_keeps_each_chapter_once() {
    run(changed_run());
}

async fn changed_run() {
    let rig = changing().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let owner = screen.selection_owner();
    screen.restore_selection(owner.as_ref(), chapters(&[portuguese(1), portuguese(2)]));
    screen.load_more();
    details_where(&screen, |details| {
        details.paging == Paging::More && details.chapters.len() == 4
    })
    .await;
    screen.load_more();
    let whole = details_where(&screen, paged(Paging::End)).await;
    let first_page = [english(1), portuguese(1), english(2)];
    let added = [english(3), portuguese(3), english(4)];
    same(ids(&whole), chapters(&[first_page, added].concat()));
    same(whole.shelf.selected.map(|all| all.chapters), Some(1));
    details_where(&screen, acting(next(portuguese(3)))).await;
}

/// The server with the book in two languages, which answers Portuguese alone by its query.
async fn filtered_server() -> Rig {
    let rig = rig_signed_in().await;
    let only = Mock::given(method("GET"))
        .and(path(format!("/books/{AKIRA}/chapters")))
        .and(query_param("languageCode", "pt-BR"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("connection", "close")
                .set_body_json(page_body(&[portuguese(1)], None)),
        )
        .with_priority(1);
    // Mounted first, so it wins over the pages of every language.
    only.mount(rig.api.server()).await;
    serve_pages(&rig, "ASC", &[&[english(1), portuguese(1)]]).await;
    rig
}

#[test]
fn the_server_is_asked_for_the_chosen_language_and_the_choice_is_kept_offline() {
    run(chosen_run());
}

async fn chosen_run() {
    let rig = filtered_server().await;
    let screen = rig.details.open(akira());
    let both = loaded(&screen).await;
    same(ids(&both), chapters(&[english(1), portuguese(1)]));
    screen.set_language(Some("pt-BR".to_owned()));
    let one = details_where(&screen, |details| details.chapters.len() == 1).await;
    same(ids(&one), chapters(&[portuguese(1)]));
    // Another screen has it from the start, and so does one with the server gone.
    let again = rig.details.open(akira());
    let kept = loaded(&again).await;
    same(kept.language.as_deref(), Some("pt-BR"));
    drop((screen, again));
    let offline = rig.offline_signed_in();
    let away = offline.details.open(akira());
    let saved = loaded(&away).await;
    same(saved.language.as_deref(), Some("pt-BR"));
    same(ids(&saved), chapters(&[portuguese(1)]));
}
