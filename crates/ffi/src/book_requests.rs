//! `UniFFI` bindings of the `gatuno-book-requests` crate (#457).
//!
//! Two screen objects, neither with an input: [`BookRequests::open_list`] builds the list of the
//! user's requests and [`BookRequests::open_form`] the form of a new one. Both destinations are
//! for a signed-in user (`REQ-G3`). No message string crosses: errors are variants. A created
//! request reaches the open lists by itself (`REQ-G1`): the screen does not refresh for it.
//!
//! What the list screen reads from the state:
//!
//! - `source` is `Saved` when the server could not be reached and this device answered: show the
//!   offline indicator. The list may be out of date, and `Ready` then says `Unknown`: neither
//!   "that is all" nor "there is more". Retry and refresh ask the server again;
//! - `Failed` with no request is the error view, and with `BookRequestFailure.Offline` the
//!   "offline, nothing saved" view; with requests, they stay and the failure is a line;
//! - the empty view is `Ready` with no request.
//!
//! What the form screen reads: `stage` says whether submit is possible, runs or worked (`Sent`,
//! once: go back to the list), and `error` why the last submit failed.

use std::sync::Arc;

use gatuno_book_requests::domain as model;
use gatuno_book_requests::{FormScreen, ListScreen};
use gatuno_core::{ErrorCode, LinkTarget};
use gatuno_store::{MigrationSet, Migrations};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `book-requests` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct BookRequests {
    inner: gatuno_book_requests::BookRequests,
    gate: Gate,
}

impl Feature for BookRequests {
    fn migrations() -> Option<MigrationSet> {
        Some(gatuno_book_requests::BookRequests::set())
    }

    /// Over the store, the session, the client and the runtime its tasks run on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_book_requests::Wiring {
            database: over.capabilities.store.database(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_book_requests::BookRequests::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl BookRequests {
    /// The screen of the requests list. It loads on its own, so it returns at once with the
    /// loading state; the caller finishes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_list(&self) -> Result<Arc<BookRequestListScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(BookRequestListScreen {
            screen: self.inner.open_list(),
            gate: self.gate.clone(),
        }))
    }

    /// The screen of the request form, empty. The caller finishes it when the screen leaves the
    /// back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_form(&self) -> Result<Arc<BookRequestFormScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(BookRequestFormScreen {
            screen: self.inner.open_form(),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the requests list.
#[derive(Debug, uniffi::Object)]
pub struct BookRequestListScreen {
    screen: ListScreen,
    gate: Gate,
}

#[uniffi::export]
impl BookRequestListScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<BookRequestListState, ErrorCode> {
        self.gate.enter()?;
        Ok(BookRequestListState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn BookRequestListListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingList(self.screen.watch());
        self.gate.subscribe(watched, ListSink(listener))
    }

    /// Asks for the next page. It does nothing unless `load` is `Ready` with `Available`, so
    /// the screen may call it as often as it nears the end.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn load_more(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.load_more();
        Ok(())
    }

    /// Loads again from the first page; the requests shown stay until the answer.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn refresh(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.refresh();
        Ok(())
    }

    /// Loads again what failed: the next page, or the list. On a list that shows what this
    /// device saved it asks the server again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Drops the request in flight and ends the screen; every later command does nothing. Not
    /// named `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

/// The screen object of the request form.
#[derive(Debug, uniffi::Object)]
pub struct BookRequestFormScreen {
    screen: FormScreen,
    gate: Gate,
}

#[uniffi::export]
impl BookRequestFormScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<BookRequestFormState, ErrorCode> {
        self.gate.enter()?;
        Ok(BookRequestFormState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn BookRequestFormListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingForm(self.screen.watch());
        self.gate.subscribe(watched, FormSink(listener))
    }

    /// Sets the text of a field; `state()` holds it when this returns. It does nothing while
    /// the request is being sent, or after it was.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_field(&self, field: BookRequestField, text: &str) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set(field.into(), text);
        Ok(())
    }

    /// Sends the request when `stage` is `Ready`, and does nothing otherwise.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command. Why a submit failed is
    /// `error` of the state.
    pub fn submit(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.submit();
        Ok(())
    }

    /// Drops the request in flight and ends the screen; every later command does nothing.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

/// What the admins did with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestStatus {
    /// Nobody decided yet.
    Pending,
    /// An admin accepted it.
    Approved,
    /// An admin refused it.
    Rejected,
    /// A status this version does not know.
    Unknown,
}

impl From<model::Status> for BookRequestStatus {
    fn from(status: model::Status) -> Self {
        match status {
            model::Status::Pending => Self::Pending,
            model::Status::Approved => Self::Approved,
            model::Status::Rejected => Self::Rejected,
            model::Status::Unknown => Self::Unknown,
        }
    }
}

/// A request of the list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookRequestItem {
    /// The id, unique in the list.
    pub request_id: String,
    /// The title of the book.
    pub title: String,
    /// Where the book can be found, as the user typed it: it may not be a URL an app opens.
    pub url: String,
    /// The address as a link; `None` when it cannot be opened and shows as plain text.
    pub link: Option<LinkTarget>,
    /// Why the user wants it.
    pub reason: Option<String>,
    /// What the admins did with it.
    pub status: BookRequestStatus,
    /// What the admin who refused it said.
    pub rejection_message: Option<String>,
    /// When it was created, in milliseconds since the Unix epoch.
    pub created_at_millis: Option<i64>,
}

impl From<&model::BookRequest> for BookRequestItem {
    fn from(request: &model::BookRequest) -> Self {
        Self {
            request_id: request.request_id.as_str().to_owned(),
            title: request.title.clone(),
            url: request.url.clone(),
            link: request.link(),
            reason: request.reason.clone(),
            status: request.status.into(),
            rejection_message: request.rejection_message.clone(),
            created_at_millis: request.created_at.map(model::Moment::as_millis),
        }
    }
}

/// Where the requests shown came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestSource {
    /// The server.
    Server,
    /// This device: they may be out of date and incomplete.
    Saved,
}

impl From<model::Source> for BookRequestSource {
    fn from(source: model::Source) -> Self {
        match source {
            model::Source::Server => Self::Server,
            model::Source::Saved | model::Source::Limited => Self::Saved,
        }
    }
}

/// Whether the list goes on after the last request shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestMore {
    /// `load_more` asks for the next page.
    Available,
    /// The server has no other request.
    Exhausted,
    /// The requests were saved on this device: there may be others.
    Unknown,
}

impl From<model::More> for BookRequestMore {
    fn from(more: model::More) -> Self {
        match more {
            model::More::Available => Self::Available,
            model::More::Exhausted => Self::Exhausted,
            model::More::Unknown => Self::Unknown,
        }
    }
}

/// Why a page was not loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestFailure {
    /// The server cannot be reached and nothing is saved.
    Offline,
    /// The user may not see book requests.
    Forbidden,
    /// Any other failure, with its shared code.
    Other {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Failure> for BookRequestFailure {
    fn from(failure: model::Failure) -> Self {
        match failure {
            model::Failure::Offline => Self::Offline,
            model::Failure::Forbidden => Self::Forbidden,
            model::Failure::Code(code) => Self::Other { code },
        }
    }
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestLoad {
    /// The first page loads and there is nothing to show yet.
    Loading,
    /// The first page loads again and what was shown stays.
    Refreshing,
    /// Nothing loads.
    Ready {
        /// Whether there is a next page.
        more: BookRequestMore,
    },
    /// The next page loads.
    LoadingMore,
    /// The next page failed. The requests stay and Retry asks for it again.
    MoreFailed {
        /// Why.
        failure: BookRequestFailure,
    },
    /// The first page failed. The requests of an earlier answer stay.
    Failed {
        /// Why.
        failure: BookRequestFailure,
    },
}

impl From<model::Load> for BookRequestLoad {
    fn from(load: model::Load) -> Self {
        match load {
            model::Load::Loading => Self::Loading,
            model::Load::Refreshing => Self::Refreshing,
            model::Load::Ready(more) => Self::Ready { more: more.into() },
            model::Load::LoadingMore => Self::LoadingMore,
            model::Load::MoreFailed(failure) => Self::MoreFailed {
                failure: failure.into(),
            },
            model::Load::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// The state of the requests list screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookRequestListState {
    /// The requests, the newest first.
    pub requests: Vec<BookRequestItem>,
    /// Where they came from; none until a first page was loaded.
    pub source: Option<BookRequestSource>,
    /// Where the list is in loading.
    pub load: BookRequestLoad,
}

impl From<&model::ListState> for BookRequestListState {
    fn from(state: &model::ListState) -> Self {
        Self {
            requests: state.requests.iter().map(BookRequestItem::from).collect(),
            source: state.source.map(BookRequestSource::from),
            load: state.load.into(),
        }
    }
}

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestField {
    /// The title of the book, required.
    Title,
    /// Where the book is, required.
    Url,
    /// Why the user wants it, optional.
    Reason,
}

impl From<BookRequestField> for model::Field {
    fn from(field: BookRequestField) -> Self {
        match field {
            BookRequestField::Title => Self::Title,
            BookRequestField::Url => Self::Url,
            BookRequestField::Reason => Self::Reason,
        }
    }
}

/// What a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestFieldState {
    /// Nothing, or only spaces.
    Empty,
    /// Something that is not what the field asks for.
    Invalid,
    /// More characters than the server keeps: 255 for the title and the URL, 1000 for the reason.
    TooLong,
    /// Something that can be sent.
    Valid,
}

impl From<model::FieldState> for BookRequestFieldState {
    fn from(state: model::FieldState) -> Self {
        match state {
            model::FieldState::Empty => Self::Empty,
            model::FieldState::Invalid => Self::Invalid,
            model::FieldState::TooLong => Self::TooLong,
            model::FieldState::Valid => Self::Valid,
        }
    }
}

/// Where the form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestFormStage {
    /// A required field is empty, or a field is invalid or too long.
    NotReady,
    /// The form can be submitted.
    Ready,
    /// The request is being sent.
    Submitting,
    /// The server created the request. Nothing changes the form any more.
    Sent,
}

impl From<model::Stage> for BookRequestFormStage {
    fn from(stage: model::Stage) -> Self {
        match stage {
            model::Stage::NotReady => Self::NotReady,
            model::Stage::Ready => Self::Ready,
            model::Stage::Submitting => Self::Submitting,
            model::Stage::Sent => Self::Sent,
        }
    }
}

/// Why the server refused a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestRefusal {
    /// The server says it is empty.
    Empty,
    /// The server says it is too long.
    TooLong,
    /// The server refuses it for another reason.
    Invalid,
}

impl From<model::Refusal> for BookRequestRefusal {
    fn from(refusal: model::Refusal) -> Self {
        match refusal {
            model::Refusal::Empty => Self::Empty,
            model::Refusal::TooLong => Self::TooLong,
            model::Refusal::Invalid => Self::Invalid,
        }
    }
}

/// Why a submit failed. The entered values are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookRequestSubmitFailure {
    /// The server cannot be reached. Nothing was sent and nothing is queued.
    Offline,
    /// The server refused what fields hold; at least one is set.
    Refused {
        /// Why it refused the title.
        title: Option<BookRequestRefusal>,
        /// Why it refused the URL.
        url: Option<BookRequestRefusal>,
        /// Why it refused the reason.
        reason: Option<BookRequestRefusal>,
    },
    /// The user may not ask for books.
    Forbidden,
    /// The request went out and no usable answer came: the server may have created it. Say so,
    /// and to look at the list, which loads again, before sending it twice.
    Unconfirmed,
    /// Any other failure, with its shared code.
    Other {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::SubmitError> for BookRequestSubmitFailure {
    fn from(error: model::SubmitError) -> Self {
        match error {
            model::SubmitError::Offline => Self::Offline,
            model::SubmitError::Refused(fields) => Self::Refused {
                title: fields.title.map(BookRequestRefusal::from),
                url: fields.url.map(BookRequestRefusal::from),
                reason: fields.reason.map(BookRequestRefusal::from),
            },
            model::SubmitError::Forbidden => Self::Forbidden,
            model::SubmitError::Unconfirmed => Self::Unconfirmed,
            model::SubmitError::Failed(code) => Self::Other { code },
        }
    }
}

/// The state of the request form screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookRequestFormState {
    /// The title, as typed.
    pub title: String,
    /// The URL, as typed.
    pub url: String,
    /// The reason, as typed.
    pub reason: String,
    /// What the title is.
    pub title_state: BookRequestFieldState,
    /// What the URL is.
    pub url_state: BookRequestFieldState,
    /// What the reason is; it may be empty.
    pub reason_state: BookRequestFieldState,
    /// Where the form is.
    pub stage: BookRequestFormStage,
    /// Why the last submit failed, until a field changes or the next submit.
    pub error: Option<BookRequestSubmitFailure>,
}

impl From<&model::FormState> for BookRequestFormState {
    fn from(state: &model::FormState) -> Self {
        Self {
            title: state.title.clone(),
            url: state.url.clone(),
            reason: state.reason.clone(),
            title_state: state.title_state.into(),
            url_state: state.url_state.into(),
            reason_state: state.reason_state.into(),
            stage: state.stage.into(),
            error: state.error.map(BookRequestSubmitFailure::from),
        }
    }
}

/// Who is told the state of the list. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait BookRequestListListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: BookRequestListState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// Who is told the state of the form. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait BookRequestFormListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: BookRequestFormState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements for the list.
struct ListSink(Arc<dyn BookRequestListListener>);

impl Listener for ListSink {
    type Value = BookRequestListState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The bridge's listener over the interface Kotlin implements for the form.
struct FormSink(Arc<dyn BookRequestFormListener>);

impl Listener for FormSink {
    type Value = BookRequestFormState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state of the list as one subscription watches it.
struct WatchingList(watch::Receiver<model::ListState>);

impl Watched for WatchingList {
    type Value = BookRequestListState;

    fn current(&self) -> BookRequestListState {
        BookRequestListState::from(&*self.0.borrow())
    }

    async fn changed(&mut self) -> Option<BookRequestListState> {
        self.0.changed().await.ok()?;
        Some(BookRequestListState::from(&*self.0.borrow_and_update()))
    }
}

/// The state of the form as one subscription watches it.
struct WatchingForm(watch::Receiver<model::FormState>);

impl Watched for WatchingForm {
    type Value = BookRequestFormState;

    fn current(&self) -> BookRequestFormState {
        BookRequestFormState::from(&*self.0.borrow())
    }

    async fn changed(&mut self) -> Option<BookRequestFormState> {
        self.0.changed().await.ok()?;
        Some(BookRequestFormState::from(&*self.0.borrow_and_update()))
    }
}

#[cfg(test)]
mod tests {
    use gatuno_book_requests::domain as model;
    use gatuno_core::ErrorCode;

    use super::{
        BookRequestFailure, BookRequestFormStage, BookRequestFormState, BookRequestItem,
        BookRequestListState, BookRequestLoad, BookRequestMore, BookRequestRefusal,
        BookRequestSource, BookRequestStatus, BookRequestSubmitFailure,
    };

    fn request() -> model::BookRequest {
        model::BookRequest {
            request_id: model::RequestId::new("r1").unwrap(),
            title: "Akira".to_owned(),
            url: "https://books.example/akira".to_owned(),
            reason: None,
            status: model::Status::Rejected,
            rejection_message: Some("no source".to_owned()),
            created_at: Some(model::Moment::from_millis(7)),
        }
    }

    /// The address and the link that cross for a request at `url`.
    fn crossed(url: &str) -> (String, Option<String>) {
        let item = BookRequestItem::from(&model::BookRequest {
            url: url.to_owned(),
            ..request()
        });
        (item.url, item.link.map(|link| link.as_str().to_owned()))
    }

    #[test]
    fn an_address_crosses_as_a_link_only_when_it_can_be_opened() {
        let web = "https://books.example/akira";
        assert_eq!(crossed(web), (web.to_owned(), Some(web.to_owned())));
        let named = "https://ana@books.example/";
        assert_eq!(crossed(named), (named.to_owned(), None));
    }

    #[test]
    fn a_saved_list_crosses_as_saved_and_of_unknown_length() {
        let state = BookRequestListState::from(&model::ListState {
            requests: vec![request()],
            source: Some(model::Source::Saved),
            load: model::Load::Ready(model::More::Unknown),
        });
        let item = &state.requests[0];
        assert_eq!(state.source, Some(BookRequestSource::Saved));
        assert_eq!(
            state.load,
            BookRequestLoad::Ready {
                more: BookRequestMore::Unknown
            }
        );
        assert_eq!(item.request_id, "r1");
        assert_eq!(item.status, BookRequestStatus::Rejected);
        assert_eq!(item.rejection_message.as_deref(), Some("no source"));
        assert_eq!(item.created_at_millis, Some(7));
    }

    #[test]
    fn the_failures_of_a_page_keep_their_place_and_their_code() {
        let code = ErrorCode::ServerError;
        assert_eq!(
            BookRequestLoad::from(model::Load::MoreFailed(model::Failure::Code(code))),
            BookRequestLoad::MoreFailed {
                failure: BookRequestFailure::Other { code }
            }
        );
        assert_eq!(
            BookRequestLoad::from(model::Load::Failed(model::Failure::Offline)),
            BookRequestLoad::Failed {
                failure: BookRequestFailure::Offline
            }
        );
    }

    #[test]
    fn a_refused_field_crosses_under_its_own_name() {
        let mut form = model::FormState::empty();
        form.edit(model::Field::Title, "Akira");
        form.edit(model::Field::Url, "https://books.example/akira");
        form.submit().unwrap();
        form.finish(Err(model::SubmitError::Refused(model::Refusals {
            url: Some(model::Refusal::Invalid),
            ..model::Refusals::default()
        })));
        let state = BookRequestFormState::from(&form);
        assert_eq!(state.stage, BookRequestFormStage::Ready);
        assert_eq!(state.title, "Akira");
        assert_eq!(
            state.error,
            Some(BookRequestSubmitFailure::Refused {
                title: None,
                url: Some(BookRequestRefusal::Invalid),
                reason: None,
            })
        );
    }
}
