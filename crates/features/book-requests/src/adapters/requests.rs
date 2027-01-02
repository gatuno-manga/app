//! The requests port over the HTTP client and the saved rows.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{Ask, ErrorCode, RequestScope, UserId, Waiting};
use gatuno_http::{Http, HttpError, Response, endpoint};
use gatuno_session::Session;
use gatuno_store::{Database, HasErrorCode, Read, ReadError, Source as ReadFrom, read_through};

use super::cache::Cache;
use super::wire::{body_of, id_of, page_of, refusals_of};
use crate::domain::{
    BookRequest, CacheError, Draft, Failure, Journal, Mark, PAGE_SIZE, Page, PortFuture, Requests,
    Source, SubmitError, is_whole_list,
};

/// How long sending a creation may take.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a creation waits for its answer. It is longer than for a read: giving up on one the
/// server is still working on leaves the user not knowing whether to send it again.
const RECEIVE_TIMEOUT: Duration = Duration::from_secs(20);

const FORBIDDEN: u16 = 403;

/// `/book-requests` of the server, and the saved requests.
#[derive(Debug)]
pub struct ServerRequests {
    http: Arc<Http>,
    cache: Cache,
}

/// A failed request, as the read-through helper wants it: with its shared code.
#[derive(Debug, Clone, Copy)]
struct Refused(HttpError);

impl HasErrorCode for Refused {
    fn error_code(&self) -> ErrorCode {
        self.0.code()
    }
}

impl ServerRequests {
    /// The port over the client, over the store with the session its rows are checked against,
    /// and over the journal of what this process creates.
    #[must_use]
    pub fn new(
        http: Arc<Http>,
        saved: (Arc<Database>, Arc<Session>),
        journal: Arc<Journal>,
    ) -> Self {
        Self {
            http,
            cache: Cache::new(saved, journal),
        }
    }

    async fn fetch(
        &self,
        (user, number): (&UserId, u32),
        waiting: Waiting,
    ) -> Result<Page, Refused> {
        let target = format!(
            "{}?page={number}&limit={PAGE_SIZE}",
            endpoint::BOOK_REQUESTS_ME
        );
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Refused)?;
        page_of(reply.body(), user).ok_or(Refused(HttpError::Malformed))
    }

    async fn post(&self, draft: Draft) -> Result<BookRequest, SubmitError> {
        let sent = self
            .http
            .post(endpoint::BOOK_REQUESTS)
            .header("content-type", "application/json")
            .body(body_of(&draft))
            .timeouts(SEND_TIMEOUT, RECEIVE_TIMEOUT)
            .any_status()
            .send()
            .await;
        let reply = sent.map_err(refusal_of)?;
        created_by(&reply, draft)
    }
}

impl Requests for ServerRequests {
    fn page<'port>(
        &'port self,
        scope: &'port RequestScope,
        asked: (u32, Mark, Ask),
    ) -> PortFuture<'port, Result<Page, Failure>> {
        Box::pin(load(self, scope, asked))
    }

    fn create(&self, draft: Draft) -> PortFuture<'_, Result<BookRequest, SubmitError>> {
        Box::pin(self.post(draft))
    }

    fn save(&self, scope: &RequestScope, request: &BookRequest) {
        settle(self.cache.insert(scope, request));
    }

    fn forget_departed(&self) {
        settle(self.cache.forget_departed());
    }
}

async fn load(
    port: &ServerRequests,
    scope: &RequestScope,
    (number, since, ask): (u32, Mark, Ask),
) -> Result<Page, Failure> {
    let user = scope
        .user_id()
        .ok_or(Failure::Code(ErrorCode::Unauthorized))?;
    if number <= 1 {
        return first(port, scope, (user, since, ask)).await;
    }
    let fetched = port.fetch((user, number), Waiting::Full).await;
    let page = fetched.map_err(failure_of)?;
    settle(if is_whole_list(page.listed) {
        port.cache.replace((scope, since), &page.requests)
    } else {
        port.cache.append(scope, &page.requests)
    });
    Ok(page)
}

/// Page 1, or the saved requests when the server does not answer (`REQ-G2`).
async fn first(
    port: &ServerRequests,
    scope: &RequestScope,
    (user, since, ask): (&UserId, Mark, Ask),
) -> Result<Page, Failure> {
    let cache = &port.cache;
    let store = |page: &Page| {
        settle(cache.replace((scope, since), &page.requests));
        Ok(())
    };
    // Rows that cannot be read count as none.
    let rows = || Ok(cache.read(scope).unwrap_or(None).map(saved));
    let read = read_through(
        (&*port.http, ask),
        |waiting| port.fetch((user, 1), waiting),
        (rows, store),
    );
    match read.await {
        Ok(Read { value, source, .. }) => Ok(Page {
            source: source_of(source),
            ..value
        }),
        Err(ReadError::Offline) => Err(Failure::Offline),
        Err(ReadError::Failed(refused)) => Err(failure_of(refused)),
    }
}

/// A failure of the saved rows is logged where it happens and never loses an answer.
fn settle(stored: Result<(), CacheError>) {
    stored.unwrap_or(());
}

const fn saved(requests: Vec<BookRequest>) -> Page {
    Page {
        listed: requests.len(),
        requests,
        source: Source::Saved,
    }
}

const fn source_of(source: ReadFrom) -> Source {
    match source {
        ReadFrom::Network => Source::Server,
        ReadFrom::Cache => Source::Saved,
        ReadFrom::Limited => Source::Limited,
    }
}

const fn failure_of(Refused(error): Refused) -> Failure {
    match error {
        HttpError::Offline => Failure::Offline,
        HttpError::Status {
            status: FORBIDDEN, ..
        } => Failure::Forbidden,
        other => Failure::Code(other.code()),
    }
}

/// The request of an answer to a creation.
fn created_by(reply: &Response, draft: Draft) -> Result<BookRequest, SubmitError> {
    if !reply.status().is_success() {
        return Err(refusal(reply.status().as_u16(), reply.body()));
    }
    id_of(reply.body())
        .map(|request_id| BookRequest::created(request_id, draft))
        .ok_or(SubmitError::Unconfirmed)
}

/// Why the server refused a creation. A gateway that gave up on the server says nothing about
/// what the server did.
fn refusal(status: u16, body: &[u8]) -> SubmitError {
    let validation = SubmitError::Failed(ErrorCode::Validation);
    match status {
        400 => refusals_of(body).map_or(validation, SubmitError::Refused),
        // The server refused the token and the client could not get another for now. When it
        // never will, the client answers "session ended" and not this.
        401 => SubmitError::Failed(ErrorCode::Transient),
        FORBIDDEN => SubmitError::Forbidden,
        404 => SubmitError::Failed(ErrorCode::NotFound),
        429 => SubmitError::Failed(ErrorCode::TooManyRequests),
        402..=499 => validation,
        502 | 504 => SubmitError::Unconfirmed,
        _ => SubmitError::Failed(ErrorCode::ServerError),
    }
}

/// Why a creation got no answer. A connection that broke after it opened says nothing about what
/// the server did.
const fn refusal_of(error: HttpError) -> SubmitError {
    match error {
        HttpError::Offline => SubmitError::Offline,
        HttpError::Transient | HttpError::DeadlineExceeded => SubmitError::Unconfirmed,
        other => SubmitError::Failed(other.code()),
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::ErrorCode;
    use gatuno_http::HttpError;

    use super::{Refused, failure_of, refusal, refusal_of};
    use crate::domain::{Failure, SubmitError};

    const fn status(status: u16) -> HttpError {
        HttpError::Status {
            status,
            code: ErrorCode::ServerError,
            wait: None,
        }
    }

    #[test]
    fn an_answer_that_never_came_is_unconfirmed_and_a_refusal_is_not() {
        let unknown = [HttpError::Transient, HttpError::DeadlineExceeded];
        assert_eq!(unknown.map(refusal_of), [SubmitError::Unconfirmed; 2]);
        assert_eq!(refusal_of(HttpError::Offline), SubmitError::Offline);
        assert_eq!(
            refusal_of(HttpError::SessionEnded),
            SubmitError::Failed(ErrorCode::SessionEnded)
        );
        let gateways = [502, 504].map(|status| refusal(status, b""));
        assert_eq!(gateways, [SubmitError::Unconfirmed; 2]);
    }

    #[test]
    fn a_page_the_user_may_not_see_is_forbidden() {
        assert_eq!(failure_of(Refused(status(403))), Failure::Forbidden);
        assert_eq!(
            failure_of(Refused(HttpError::Transient)),
            Failure::Code(ErrorCode::Transient)
        );
    }
}
