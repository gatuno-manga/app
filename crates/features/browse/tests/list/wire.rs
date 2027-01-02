//! What the filter puts on the wire, read by a server shaped as `gatuno-manga/api` at
//! `1bddf0d48a1db8288c8bfcd128ac03ac799d8cee` (`book-page-options.dto.ts`, `to-array.decorator.ts`,
//! `books/application/strategies`): a list is a repeated parameter, a logic is `and` or `or`, a
//! publication of 0 and an unknown parameter are refused with a 400.

use gatuno_browse::domain::{
    FilterEdit, Load, Opening, Options, Pick, SensitiveClass, State, TagPick,
};
use gatuno_content::{BookType, Logic, PublicationOperator};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, recorded_with};
use serde_json::{Value, json};

use crate::common::label_id;
use crate::rig::{Rig, real, until};

/// A list of tags or authors, which the api answers as a bare array.
fn labels(names: &[(u32, &str)]) -> Value {
    let entries: Vec<Value> = names
        .iter()
        .map(|(number, name)| json!({"id": label_id(*number), "name": name, "altNames": []}))
        .collect();
    entries.into()
}

async fn api() -> HttpMock {
    let api = HttpMock::start().await;
    let empty = recorded_with(
        "books",
        &json!({"data": [], "metadata": {"total": 0, "page": 1, "lastPage": 0}}),
    )
    .expect("recorded");
    let answers = [
        ("/books", empty),
        ("/tags", labels(&[(1, "Ação & Aventura"), (2, "Drama")])),
        ("/authors", labels(&[(11, "Ōtomo"), (12, "Toriyama")])),
    ];
    for (route, body) in answers {
        let answer = ResponseTemplate::new(200).set_body_json(body);
        let mock = Mock::given(method("GET")).and(path(route));
        mock.respond_with(answer).mount(api.server()).await;
    }
    api
}

/// The raw query string of the last request for the list.
async fn last_query(api: &HttpMock) -> String {
    let received = api.server().received_requests().await.expect("recorded");
    let mut books = received.iter().filter(|each| each.url.path() == "/books");
    let last = books.next_back().expect("a request");
    last.url.query().unwrap_or_default().to_owned()
}

fn lists_are_ready(state: &State) -> bool {
    let sheet = state.sheet.as_ref();
    sheet.is_some_and(|sheet| {
        [&sheet.tags, &sheet.authors]
            .iter()
            .all(|each| matches!(each, Options::Ready(_)))
    })
}

const fn is_ready(state: &State) -> bool {
    matches!(state.load, Load::Ready(_))
}

/// What the server is asked for after `edits` are applied, past the paging and the order.
async fn sent(edits: &[FilterEdit], search: &str) -> String {
    let api = api().await;
    let screen = Rig::on(&api.uri()).browse.open(Opening::default());
    until(&screen, is_ready).await;
    screen.open_filters();
    until(&screen, lists_are_ready).await;
    for edit in edits {
        screen.edit_filter(edit);
    }
    screen.search(search);
    screen.apply_filters();
    until(&screen, is_ready).await;
    let query = last_query(&api).await;
    let paging = "page=1&limit=20&orderBy=createdAt&order=DESC";
    let rest = query.strip_prefix(paging).expect("the paging comes first");
    rest.to_owned()
}

#[test]
fn an_empty_filter_sends_no_parameter() {
    real(async {
        let idle = [
            FilterEdit::Year(Some(0)),
            FilterEdit::Operator(PublicationOperator::AtLeast),
            FilterEdit::TagLogic(Logic::Any),
            FilterEdit::ExcludedTagLogic(Logic::All),
            FilterEdit::AuthorLogic(Logic::Any),
        ];
        assert_eq!(sent(&idle, "").await, "");
    });
}

#[test]
fn every_part_of_the_filter_is_sent_as_the_api_reads_it() {
    real(async {
        let edits = [
            FilterEdit::Year(Some(1997)),
            FilterEdit::Operator(PublicationOperator::AtMost),
            FilterEdit::Type(BookType::Other, Pick::Chosen),
            FilterEdit::Type(BookType::Manga, Pick::Chosen),
            FilterEdit::Sensitive(SensitiveClass::Gore, Pick::Chosen),
            FilterEdit::Sensitive(SensitiveClass::Safe, Pick::Chosen),
            FilterEdit::Tag(label_id(1), TagPick::Included),
            FilterEdit::Tag(label_id(2), TagPick::Excluded),
            FilterEdit::Author(label_id(11), Pick::Chosen),
            FilterEdit::Author(label_id(12), Pick::Chosen),
            FilterEdit::AuthorLogic(Logic::Any),
        ];
        let wanted = format!(
            "&publication=1997&publicationOperator=lte&type=manga&type=other\
             &sensitiveContent=Safe&sensitiveContent=Gore&tags={}&tagsLogic=and\
             &excludeTags={}&excludeTagsLogic=or&authors={}&authors={}&authorsLogic=or",
            label_id(1),
            label_id(2),
            label_id(11),
            label_id(12),
        );
        assert_eq!(sent(&edits, "").await, wanted);
    });
}

#[test]
fn every_operator_has_its_word() {
    real(async {
        let words = [
            (PublicationOperator::Before, "lt"),
            (PublicationOperator::After, "gt"),
            (PublicationOperator::Equal, "eq"),
            (PublicationOperator::AtMost, "lte"),
            (PublicationOperator::AtLeast, "gte"),
        ];
        for (operator, word) in words {
            let edits = [FilterEdit::Operator(operator), FilterEdit::Year(Some(2020))];
            let wanted = format!("&publication=2020&publicationOperator={word}");
            assert_eq!(sent(&edits, "").await, wanted);
        }
    });
}

#[test]
fn a_filter_goes_with_a_search_whose_special_characters_are_encoded() {
    real(async {
        let exclude = [FilterEdit::Tag(label_id(1), TagPick::Excluded)];
        let wanted = format!(
            "&search=a%26type%3Dbook%20%2B%20100%25%20%23%C3%A9\
             &excludeTags={}&excludeTagsLogic=or",
            label_id(1)
        );
        assert_eq!(sent(&exclude, " a&type=book + 100% #é ").await, wanted);
    });
}
