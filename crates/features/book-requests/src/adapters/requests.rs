//! The requests port over the HTTP client and the saved rows.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{ErrorCode, RequestScope, UserId};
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

const BAD_REQUEST: u16 = 400;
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

    async fn fetch(&self, user: &UserId, number: u32) -> Result<Page, Refused> {
        let target = format!(
            "{}?page={number}&limit={PAGE_SIZE}",
            endpoint::BOOK_REQUESTS_ME
        );
        let reply = self.http.get(&target).send().await.map_err(Refused)?;
        page_of(reply.body(), user).ok_or(Refused(HttpError::Malformed))
    }

    async fn post(&self, draft: Draft) -> Result<BookRequest, SubmitError> {
        let sent = self
            .http
            .post(endpoint::BOOK_REQUESTS)
            .header("content-type", "application/json")
            .body(body_of(&draft))
            .timeouts(SEND_TIMEOUT, RECEIVE_TIMEOUT)
            .answer_on(BAD_REQUEST)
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
        asked: (u32, Mark),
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
    (number, since): (u32, Mark),
) -> Result<Page, Failure> {
    let user = scope
        .user_id()
        .ok_or(Failure::Code(ErrorCode::Unauthorized))?;
    if number <= 1 {
        return first(port, scope, (user, since)).await;
    }
    let page = port.fetch(user, number).await.map_err(failure_of)?;
    settle(if is_whole_list(page.listed) {
        port.cache.replace((scope, since), &page.requests)
    } else {
        port.cache.append(scope, &page.requests)
    });
    Ok(page)
}

/// Page 1, or the saved requests when the server cannot be reached (`REQ-G2`).
async fn first(
    port: &ServerRequests,
    scope: &RequestScope,
    (user, since): (&UserId, Mark),
) -> Result<Page, Failure> {
    let cache = &port.cache;
    let read = read_through(
        || port.fetch(user, 1),
        // Rows that cannot be read count as none.
        || Ok(cache.read(scope).unwrap_or(None).map(saved)),
        |page| {
            settle(cache.replace((scope, since), &page.requests));
            Ok(())
        },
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

/// The request of an answer to a creation: a 2xx, or the 400 that says which field is wrong.
fn created_by(reply: &Response, draft: Draft) -> Result<BookRequest, SubmitError> {
    if reply.status().as_u16() == BAD_REQUEST {
        let refusals = refusals_of(reply.body());
        return Err(refusals.map_or(
            SubmitError::Failed(ErrorCode::Validation),
            SubmitError::Refused,
        ));
    }
    id_of(reply.body())
        .map(|request_id| BookRequest::created(request_id, draft))
        .ok_or(SubmitError::Unconfirmed)
}

/// Why no request was created. A connection that broke after it opened, and a gateway that gave
/// up on the server, say nothing about what the server did.
const fn refusal_of(error: HttpError) -> SubmitError {
    match error {
        HttpError::Offline => SubmitError::Offline,
        HttpError::Transient
        | HttpError::DeadlineExceeded
        | HttpError::Status {
            status: 502 | 504, ..
        } => SubmitError::Unconfirmed,
        HttpError::Status {
            status: FORBIDDEN, ..
        } => SubmitError::Forbidden,
        other => SubmitError::Failed(other.code()),
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::ErrorCode;
    use gatuno_http::HttpError;

    use super::{Refused, failure_of, refusal_of};
    use crate::domain::{Failure, SubmitError};

    const fn status(status: u16) -> HttpError {
        HttpError::Status {
            status,
            code: ErrorCode::ServerError,
        }
    }

    #[test]
    fn an_answer_that_never_came_is_unconfirmed_and_a_refusal_is_not() {
        let unknown = [
            HttpError::Transient,
            HttpError::DeadlineExceeded,
            status(502),
            status(504),
        ];
        assert_eq!(unknown.map(refusal_of), [SubmitError::Unconfirmed; 4]);
        assert_eq!(refusal_of(HttpError::Offline), SubmitError::Offline);
        assert_eq!(refusal_of(status(403)), SubmitError::Forbidden);
        assert_eq!(
            refusal_of(status(500)),
            SubmitError::Failed(ErrorCode::ServerError)
        );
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
