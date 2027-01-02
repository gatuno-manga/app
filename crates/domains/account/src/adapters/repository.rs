//! The repository port over the HTTP client and the cached row: `GET /users/me` through the
//! read-through helper of the store, and the two uploads.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{Ask, ErrorCode, RequestScope, UserId, Waiting};
use gatuno_http::{Http, HttpError, Response, endpoint};
use gatuno_session::Session;
use gatuno_store::{Database, HasErrorCode, Read, ReadError, Source, read_through};

use super::cache::Cache;
use super::multipart::form;
use super::wire::parse;
use crate::domain::{
    CacheError, ImageKind, Loaded, Origin, PortFuture, Profile, ProfileRepository, RefreshError,
    Stored, Upload, UploadError,
};

/// How long sending an upload may take (`USER-C10`).
pub const UPLOAD_SEND_TIMEOUT: Duration = Duration::from_secs(60);
/// How long an upload waits for the answer of the server (`USER-C10`).
pub const UPLOAD_RECEIVE_TIMEOUT: Duration = Duration::from_secs(30);

/// The profile endpoint of the server and the cached profile row.
#[derive(Debug, Clone)]
pub struct ServerProfiles {
    http: Arc<Http>,
    cache: Cache,
}

/// A failed request, as the read-through helper wants it: with its shared code.
#[derive(Debug, Clone, Copy)]
struct Failure(HttpError);

impl HasErrorCode for Failure {
    fn error_code(&self) -> ErrorCode {
        self.0.code()
    }
}

impl ServerProfiles {
    /// The repository over the client, and over the store and the session a write is checked
    /// against.
    #[must_use]
    pub const fn new(http: Arc<Http>, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            http,
            cache: Cache::new(database, session),
        }
    }

    /// `GET /users/me`. An answer that is not the profile of `user` is a malformed one.
    async fn fetch(&self, user: &UserId, waiting: Waiting) -> Result<Profile, Failure> {
        let request = self.http.get(endpoint::USERS_ME).waiting(waiting);
        let sent = request.send().await;
        sent.and_then(|reply| profile_of(&reply, user))
            .map_err(Failure)
    }

    async fn load(&self, scope: &RequestScope) -> Result<Loaded, RefreshError> {
        let user = scope.user_id().ok_or(RefreshError::SignedOut)?;
        let read = read_through(
            (&*self.http, Ask::Saved),
            |waiting| self.fetch(user, waiting),
            (
                // A cache that cannot be read counts as nothing cached.
                || Ok(self.cache.read(user).unwrap_or(None)),
                // The caller stores it, once it knows that no newer answer came meanwhile.
                |_profile: &Profile| Ok(()),
            ),
        );
        loaded(read.await)
    }

    async fn send(&self, scope: &RequestScope, upload: Upload) -> Result<Profile, UploadError> {
        let user = scope.user_id().ok_or(UploadError::SignedOut)?;
        let (kind, body) = (upload.kind, form(&upload));
        drop(upload);
        let request = self
            .http
            .patch(path_of(kind))
            .header("content-type", &body.content_type)
            .body(body.body)
            .timeouts(UPLOAD_SEND_TIMEOUT, UPLOAD_RECEIVE_TIMEOUT);
        let reply = request.send().await.map_err(|error| refusal(error, kind))?;
        profile_of(&reply, user).map_err(|error| refusal(error, kind))
    }
}

impl ProfileRepository for ServerProfiles {
    fn cached(&self, user: &UserId) -> Result<Option<Profile>, CacheError> {
        self.cache.read(user)
    }

    fn refresh<'port>(
        &'port self,
        scope: &'port RequestScope,
    ) -> PortFuture<'port, Result<Loaded, RefreshError>> {
        Box::pin(self.load(scope))
    }

    fn upload<'port>(
        &'port self,
        scope: &'port RequestScope,
        upload: Upload,
    ) -> PortFuture<'port, Result<Profile, UploadError>> {
        Box::pin(self.send(scope, upload))
    }

    fn store(&self, scope: &RequestScope, profile: &Profile) -> Result<Stored, CacheError> {
        self.cache.store(scope, profile)
    }

    fn forget(&self, user: &UserId) -> Result<(), CacheError> {
        self.cache.forget(user)
    }

    fn clear(&self) -> Result<(), CacheError> {
        self.cache.clear()
    }
}

const fn path_of(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::Avatar => endpoint::USERS_ME_AVATAR,
        ImageKind::Banner => endpoint::USERS_ME_BANNER,
    }
}

/// The profile in a 2xx answer, which must be the profile of `user`.
fn profile_of(reply: &Response, user: &UserId) -> Result<Profile, HttpError> {
    parse(reply.body())
        .filter(|profile| profile.user_id == *user)
        .ok_or(HttpError::Malformed)
}

/// What the helper answered, as the port says it.
fn loaded(read: Result<Read<Profile>, ReadError<Failure>>) -> Result<Loaded, RefreshError> {
    match read {
        Ok(read) => Ok(Loaded {
            origin: origin_of(read.source),
            profile: read.value,
        }),
        Err(ReadError::Offline) => Err(RefreshError::Failed(ErrorCode::Offline)),
        Err(ReadError::Failed(failure)) => Err(refresh_failure(failure.0)),
    }
}

const fn origin_of(source: Source) -> Origin {
    match source {
        Source::Network => Origin::Server,
        Source::Cache => Origin::Cache,
        Source::Limited => Origin::Limited,
    }
}

const fn refresh_failure(error: HttpError) -> RefreshError {
    match error {
        HttpError::Stale | HttpError::SessionEnded => RefreshError::SignedOut,
        other => RefreshError::Failed(other.code()),
    }
}

/// Why the server did not take an upload (`USER-C11`): the reasons of v0.4.1 by status, and
/// a result of an older session as "signed out".
const fn refusal(error: HttpError, kind: ImageKind) -> UploadError {
    match error {
        HttpError::Stale | HttpError::SessionEnded => UploadError::SignedOut,
        HttpError::Offline | HttpError::Transient | HttpError::Tls => UploadError::Network,
        HttpError::Status { status, .. } => refused_status(status, kind),
        _ => UploadError::Unknown,
    }
}

const fn refused_status(status: u16, kind: ImageKind) -> UploadError {
    match status {
        400 | 415 => UploadError::UnsupportedType,
        413 => UploadError::TooLarge {
            limit_megabytes: kind.max_megabytes(),
        },
        401 | 403 => UploadError::Forbidden,
        _ => UploadError::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::ErrorCode;
    use gatuno_http::HttpError;

    use super::{refresh_failure, refusal};
    use crate::domain::{ImageKind, RefreshError, UploadError};

    const fn status(status: u16) -> HttpError {
        HttpError::Status {
            status,
            code: ErrorCode::Validation,
            wait: None,
        }
    }

    #[test]
    fn each_status_of_a_refused_upload_has_its_reason() {
        let reasons = [
            (400, UploadError::UnsupportedType),
            (415, UploadError::UnsupportedType),
            (413, UploadError::TooLarge { limit_megabytes: 5 }),
            (401, UploadError::Forbidden),
            (403, UploadError::Forbidden),
            (422, UploadError::Unknown),
            // No variant says "try again later" yet.
            (429, UploadError::Unknown),
            (500, UploadError::Unknown),
        ];
        let seen = reasons.map(|(code, _)| (code, refusal(status(code), ImageKind::Avatar)));
        assert_eq!(seen, reasons);
    }

    #[test]
    fn a_banner_the_server_finds_too_large_names_its_own_limit() {
        let limit_megabytes = 10;
        assert_eq!(
            refusal(status(413), ImageKind::Banner),
            UploadError::TooLarge { limit_megabytes }
        );
    }

    #[test]
    fn a_failure_with_no_answer_is_a_network_failure() {
        let reasons = [HttpError::Offline, HttpError::Transient, HttpError::Tls]
            .map(|error| refusal(error, ImageKind::Avatar));
        assert_eq!(reasons, [UploadError::Network; 3]);
    }

    #[test]
    fn a_result_of_an_older_session_is_signed_out() {
        let older = [HttpError::Stale, HttpError::SessionEnded];
        let uploads = older.map(|error| refusal(error, ImageKind::Avatar));
        assert_eq!(uploads, [UploadError::SignedOut; 2]);
        assert_eq!(older.map(refresh_failure), [RefreshError::SignedOut; 2]);
    }

    #[test]
    fn any_other_failure_is_unknown_for_an_upload_and_its_code_for_a_fetch() {
        assert_eq!(
            refusal(HttpError::Malformed, ImageKind::Avatar),
            UploadError::Unknown
        );
        assert_eq!(
            refusal(HttpError::NoServer, ImageKind::Avatar),
            UploadError::Unknown
        );
        assert_eq!(
            refresh_failure(HttpError::Malformed),
            RefreshError::Failed(ErrorCode::ServerError)
        );
        assert_eq!(
            refresh_failure(HttpError::Offline),
            RefreshError::Failed(ErrorCode::Offline)
        );
    }
}
