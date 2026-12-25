//! The state of the request form: the text as typed, what each field and the form are, and the
//! rules between them (`REQ-C6` to `REQ-C8`).

use gatuno_core::ErrorCode;

/// The most characters of a title: the limit of the api and of its column.
const TITLE_LIMIT: usize = 255;
/// The most characters of a URL. The api checks no length but keeps 255, and fails with a 500
/// that names no field for a longer one.
const URL_LIMIT: usize = 255;
/// The most characters of a reason, the limit of the api.
const REASON_LIMIT: usize = 1000;

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The title of the book, required.
    Title,
    /// Where the book is, required.
    Url,
    /// Why the user wants it, optional.
    Reason,
}

/// What a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldState {
    /// Nothing, or only spaces. The form is not ready while a required field is.
    Empty,
    /// Something that is not what the field asks for.
    Invalid,
    /// More characters than the server keeps.
    TooLong,
    /// Something that can be sent.
    Valid,
}

/// Where the form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// A required field is empty, or a field is invalid or too long: submit does nothing.
    NotReady,
    /// The form can be submitted.
    Ready,
    /// The request is being sent: the fields do not change and submit does nothing.
    Submitting,
    /// The server created the request. The form is over: nothing changes it any more.
    Sent,
}

/// Why the server refused a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The server says it is empty.
    Empty,
    /// The server says it is too long.
    TooLong,
    /// The server refuses it for another reason.
    Invalid,
}

/// The fields the server refused; at least one is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Refusals {
    /// Why it refused the title.
    pub title: Option<Refusal>,
    /// Why it refused the URL.
    pub url: Option<Refusal>,
    /// Why it refused the reason.
    pub reason: Option<Refusal>,
}

/// Why a request was not created. The entered values are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SubmitError {
    /// The server cannot be reached. Nothing was sent and nothing is queued (`REQ-O2`).
    #[error("offline")]
    Offline,
    /// The server refused what fields hold.
    #[error("the server refused a field")]
    Refused(Refusals),
    /// The user may not ask for books.
    #[error("forbidden")]
    Forbidden,
    /// The request went out and no usable answer came: the server may have created it. The open
    /// lists load again, so the user can see whether it did before sending it twice.
    #[error("the server did not confirm")]
    Unconfirmed,
    /// Any other failure, with its shared code.
    #[error("the request failed: {0}")]
    Failed(ErrorCode),
}

/// What is sent: trimmed, and with no reason when it is blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The title.
    pub title: String,
    /// The URL.
    pub url: String,
    /// The reason.
    pub reason: Option<String>,
}

/// The state of the request form screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormState {
    /// The title, as typed.
    pub title: String,
    /// The URL, as typed.
    pub url: String,
    /// The reason, as typed.
    pub reason: String,
    /// What the title is.
    pub title_state: FieldState,
    /// What the URL is.
    pub url_state: FieldState,
    /// What the reason is. It is optional, so the form is ready with it empty, not too long.
    pub reason_state: FieldState,
    /// Where the form is.
    pub stage: Stage,
    /// Why the last submit failed, until a field changes or the next submit.
    pub error: Option<SubmitError>,
}

impl FormState {
    /// An empty form.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            title: String::new(),
            url: String::new(),
            reason: String::new(),
            title_state: FieldState::Empty,
            url_state: FieldState::Empty,
            reason_state: FieldState::Empty,
            stage: Stage::NotReady,
            error: None,
        }
    }

    /// Sets the text of a field and says whether that changed anything. It does nothing while
    /// the form is being sent, or after.
    pub fn edit(&mut self, field: Field, text: &str) -> bool {
        edit(self, field, text)
    }

    const fn text_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Title => &mut self.title,
            Field::Url => &mut self.url,
            Field::Reason => &mut self.reason,
        }
    }

    fn judge(&mut self) {
        self.title_state = filled(&self.title, TITLE_LIMIT);
        self.reason_state = filled(&self.reason, REASON_LIMIT);
        self.url_state = url_state(&self.url);
        self.stage = stage_of([self.title_state, self.url_state], self.reason_state);
    }

    /// Starts a submit and answers what to send. `None`, with nothing changed, unless the form
    /// is ready: a second submit while one runs, or after it worked, sends nothing (`REQ-C8`).
    pub fn submit(&mut self) -> Option<Draft> {
        submit(self)
    }

    /// Ends a submit. A failure keeps the values, ready to be sent again.
    pub const fn finish(&mut self, outcome: Result<(), SubmitError>) {
        (self.stage, self.error) = match outcome {
            Ok(()) => (Stage::Sent, None),
            Err(error) => (Stage::Ready, Some(error)),
        };
    }
}

fn edit(form: &mut FormState, field: Field, text: &str) -> bool {
    let editable = matches!(form.stage, Stage::NotReady | Stage::Ready);
    let held = form.text_mut(field);
    if !editable || held == text {
        return false;
    }
    text.clone_into(held);
    form.error = None;
    form.judge();
    true
}

fn submit(form: &mut FormState) -> Option<Draft> {
    if form.stage != Stage::Ready {
        return None;
    }
    form.stage = Stage::Submitting;
    form.error = None;
    let reason = form.reason.trim();
    Some(Draft {
        title: form.title.trim().to_owned(),
        url: form.url.trim().to_owned(),
        reason: (!reason.is_empty()).then(|| reason.to_owned()),
    })
}

fn stage_of(required: [FieldState; 2], reason: FieldState) -> Stage {
    if required == [FieldState::Valid; 2] && reason != FieldState::TooLong {
        Stage::Ready
    } else {
        Stage::NotReady
    }
}

/// What a free text of at most `limit` characters is, without the spaces around it.
fn filled(text: &str, limit: usize) -> FieldState {
    let text = text.trim();
    if text.is_empty() {
        FieldState::Empty
    } else if text.chars().count() > limit {
        FieldState::TooLong
    } else {
        FieldState::Valid
    }
}

fn url_state(text: &str) -> FieldState {
    match filled(text, URL_LIMIT) {
        FieldState::Valid if !has_scheme_and_host(text.trim()) => FieldState::Invalid,
        state => state,
    }
}

/// `scheme://[user@]host[:port][...]` with no space in it.
fn has_scheme_and_host(url: &str) -> bool {
    let blank = |letter: char| letter.is_whitespace() || letter.is_control();
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let place = authority
        .rsplit_once('@')
        .map_or(authority, |(_, after)| after);
    !url.contains(blank) && is_scheme(scheme) && has_host(place)
}

fn is_scheme(scheme: &str) -> bool {
    let allowed =
        |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.');
    scheme.starts_with(|first: char| first.is_ascii_alphabetic()) && scheme.chars().all(allowed)
}

/// Whether `place` is a host with an optional port. An IPv6 address is in brackets.
fn has_host(place: &str) -> bool {
    let (host, rest) = place.strip_prefix('[').map_or_else(
        || place.split_at(place.find(':').unwrap_or(place.len())),
        |inner| inner.split_once(']').unwrap_or_default(),
    );
    let port = rest.is_empty()
        || rest
            .strip_prefix(':')
            .is_some_and(|port| port.bytes().all(|byte| byte.is_ascii_digit()));
    !host.is_empty() && port
}

#[cfg(test)]
mod tests {
    use crate::domain::form::{Field, FieldState, FormState, Stage, SubmitError, url_state};

    fn ready() -> FormState {
        let mut form = FormState::empty();
        form.edit(Field::Title, "  Akira ");
        form.edit(Field::Url, " https://books.example/akira ");
        form
    }

    #[test]
    fn a_url_needs_a_scheme_and_a_host() {
        let valid = [
            "https://books.example",
            "http://books.example:8080/a?b#c",
            "https://ana@books.example/",
            "http://[::1]:80/a",
            " https://books.example/a ",
        ];
        assert_eq!(valid.map(url_state), [FieldState::Valid; 5]);
        let invalid = [
            "books.example",
            "https://",
            "https:///a",
            "https://:80",
            "https://books.example:x",
            "mailto:ana@books.example",
            "://books.example",
            "1a://books.example",
            "https://books.example/a b",
            "http://[::1",
        ];
        assert_eq!(invalid.map(url_state), [FieldState::Invalid; 10]);
        assert_eq!(url_state("  "), FieldState::Empty);
    }

    #[test]
    fn the_form_is_ready_only_with_a_title_and_a_valid_url() {
        let mut form = ready();
        assert_eq!(form.stage, Stage::Ready);
        assert_eq!(form.reason_state, FieldState::Empty);
        form.edit(Field::Title, "   ");
        assert_eq!(
            (form.title_state, form.stage),
            (FieldState::Empty, Stage::NotReady)
        );
        assert_eq!(form.submit(), None);
        form.edit(Field::Title, "Akira");
        form.edit(Field::Url, "akira");
        assert_eq!(
            (form.url_state, form.stage),
            (FieldState::Invalid, Stage::NotReady)
        );
    }

    /// A field with `length` characters in it, spaces around them not counted.
    fn with(field: Field, start: &str, length: usize) -> FormState {
        let mut form = ready();
        form.edit(field, &format!(" {start:é<length$} "));
        form
    }

    #[test]
    fn a_field_longer_than_the_server_keeps_is_too_long_and_blocks_the_form() {
        let url = "https://books.example/";
        let fits = [
            with(Field::Title, "", 255),
            with(Field::Url, url, 255),
            with(Field::Reason, "", 1000),
        ];
        assert_eq!(fits.map(|form| form.stage), [Stage::Ready; 3]);
        let title = with(Field::Title, "", 256);
        let address = with(Field::Url, url, 256);
        let reason = with(Field::Reason, "", 1001);
        let found = [title.title_state, address.url_state, reason.reason_state];
        assert_eq!(found, [FieldState::TooLong; 3]);
        let stages = [title, address, reason].map(|form| form.stage);
        assert_eq!(stages, [Stage::NotReady; 3]);
    }

    #[test]
    fn a_submit_trims_drops_a_blank_reason_and_starts_once() {
        let mut form = ready();
        form.edit(Field::Reason, "  ");
        let draft = form.submit().unwrap();
        assert_eq!(draft.title, "Akira");
        assert_eq!(draft.url, "https://books.example/akira");
        assert_eq!(draft.reason, None);
        assert_eq!(form.submit(), None);
        assert!(!form.edit(Field::Title, "Other"));
        assert_eq!(form.title, "  Akira ");
    }

    #[test]
    fn a_failure_keeps_the_values_until_an_edit_or_a_submit_clears_it() {
        let mut form = ready();
        form.submit().unwrap();
        form.finish(Err(SubmitError::Offline));
        assert_eq!(
            (form.stage, form.error),
            (Stage::Ready, Some(SubmitError::Offline))
        );
        assert_eq!(form.title, "  Akira ");
        assert!(!form.edit(Field::Title, "  Akira "));
        assert_eq!(form.error, Some(SubmitError::Offline));
        assert!(form.edit(Field::Reason, "why"));
        assert_eq!(form.error, None);
    }

    #[test]
    fn a_sent_form_is_over() {
        let mut form = ready();
        form.submit().unwrap();
        form.finish(Ok(()));
        assert_eq!(form.stage, Stage::Sent);
        assert_eq!(form.submit(), None);
        assert!(!form.edit(Field::Title, "Other"));
    }
}
