//! What `/book-requests` sends and takes, read from gatuno-manga/api at
//! 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee (`src/book-requests/`).
//!
//! - `GET /book-requests/me` answers a bare array of `BookRequestResponseDto`, the newest first,
//!   with no envelope and no paging data.
//! - `POST /book-requests` takes `CreateBookRequestDto` and answers `{"id", "message"}`.
//! - A body the validation pipe refuses is a 400 with the messages of class-validator, each
//!   starting with the name of its field. They are read here into variants and go no further.

use gatuno_core::UserId;
use serde_json::{Value, json};

use super::cache::status_of;
use crate::domain::{BookRequest, Draft, Moment, Page, Refusal, Refusals, RequestId, Source};

/// The list of an answer, all of it requests of `user`. `None` when the body is not a list or
/// holds a request of someone else. An entry with no id, title or URL is left out but counted.
pub(super) fn page_of(body: &[u8], user: &UserId) -> Option<Page> {
    let document: Value = serde_json::from_slice(body).ok()?;
    // Other routes of the api wrap their answer in `{"data": ...}`; this one does not yet.
    let entries = document
        .as_array()
        .or_else(|| document.get("data")?.as_array())?;
    let foreign = entries.iter().any(|entry| !belongs(entry, user));
    (!foreign).then(|| Page {
        requests: entries.iter().filter_map(request_of).collect(),
        listed: entries.len(),
        source: Source::Server,
    })
}

fn belongs(entry: &Value, user: &UserId) -> bool {
    let owner = entry.get("userId").and_then(Value::as_str);
    owner.is_none_or(|owner| owner.eq_ignore_ascii_case(user.as_str()))
}

fn text(entry: &Value, key: &str) -> Option<String> {
    entry.get(key)?.as_str().map(str::to_owned)
}

fn request_of(entry: &Value) -> Option<BookRequest> {
    let present = |key| text(entry, key).filter(|value| !value.trim().is_empty());
    Some(BookRequest {
        request_id: RequestId::new(&text(entry, "id")?)?,
        title: text(entry, "title")?,
        url: text(entry, "url")?,
        reason: present("reason"),
        status: status_of(&text(entry, "status").unwrap_or_default()),
        rejection_message: present("rejectionMessage"),
        created_at: text(entry, "createdAt").and_then(|date| Moment::parse(&date)),
    })
}

/// The body of a creation. No reason is no field.
pub(super) fn body_of(draft: &Draft) -> String {
    let mut body = json!({"title": draft.title, "url": draft.url});
    if let (Some(reason), Some(fields)) = (&draft.reason, body.as_object_mut()) {
        fields.insert("reason".to_owned(), json!(reason));
    }
    body.to_string()
}

/// The id of the request the server created.
pub(super) fn id_of(body: &[u8]) -> Option<RequestId> {
    let document: Value = serde_json::from_slice(body).ok()?;
    let inner = document.get("data").unwrap_or(&document);
    RequestId::new(inner.get("id")?.as_str()?)
}

/// The fields a 400 refuses. `None` when it names none the form has.
pub(super) fn refusals_of(body: &[u8]) -> Option<Refusals> {
    let document: Value = serde_json::from_slice(body).ok()?;
    let messages: Vec<&str> = document
        .get("message")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let refusals = Refusals {
        title: refusal_of(&messages, "title"),
        url: refusal_of(&messages, "url"),
        reason: refusal_of(&messages, "reason"),
    };
    (refusals != Refusals::default()).then_some(refusals)
}

/// Why `field` is refused. An empty field breaks several rules at once: being empty is the one
/// to tell.
fn refusal_of(messages: &[&str], field: &str) -> Option<Refusal> {
    let rules: Vec<&str> = messages
        .iter()
        .filter_map(|message| message.strip_prefix(field)?.strip_prefix(' '))
        .collect();
    let broken = |rule: &str| rules.iter().any(|found| found.starts_with(rule));
    if rules.is_empty() {
        None
    } else if broken("should not be empty") {
        Some(Refusal::Empty)
    } else if broken("must be shorter than") {
        Some(Refusal::TooLong)
    } else {
        Some(Refusal::Invalid)
    }
}
