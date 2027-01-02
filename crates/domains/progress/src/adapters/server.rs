//! The sync requests, read from `gatuno-manga/api` v2.7.0 (`sync.controller.ts`,
//! `reading-progress.controller.ts`, `reading-progress.service.ts`, `chapter.controller.ts`) and,
//! for the codes of a refused mark, its pull request #256.
//!
//! A run with nothing to send is `POST /sync`, whose answer is bare: `{readingProgress: {synced,
//! conflicts, lastSyncAt, results, cursor}, ...}`. A push is `POST
//! /users/me/reading-progress/sync` with `{progress: [row], lastSyncAt?}`, answered in the `data`
//! envelope with the same `{synced, results, cursor}`: one result per row, `accepted` and
//! `conflict` with the server's row, `rejected` with a reason. In both, `synced` has every row of
//! the user stamped at or after `lastSyncAt`, deleted ones included. The read marks are `POST
//! /chapters/batch/read` with a bare array of ids, answered `[{chapterId, success, reason?}]`,
//! and `POST /chapters/:id/read`. Recorded answers are in `crates/testkit/recorded/`.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{BookId, ChapterId, RequestScope, UserId};
use gatuno_http::{Http, HttpError, Response};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::domain::{
    BatchAnswer, ChapterProgress, Completion, MarkOutcome, Outcome, PullAnswer, PulledRow,
    PushAnswer, RowState, Scope, Stamp, SyncError, SyncFuture, SyncServer, UserKey, WriteError,
};

const SYNC: &str = "/sync";
const PUSH: &str = "/users/me/reading-progress/sync";
const MARKS: &str = "/chapters/batch/read";

/// The time between two marks sent on their own. The route takes 50 a minute, three times that
/// when signed in, and every route together 3 a second: 400 ms keeps under both.
const MARK_GAP: Duration = Duration::from_millis(400);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnswerWire {
    reading_progress: ProgressWire,
}

#[derive(Deserialize)]
struct ProgressWire {
    synced: Vec<RowWire>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RowWire {
    chapter_id: String,
    book_id: String,
    page_index: u32,
    total_pages: Option<u32>,
    #[serde(deserialize_with = "completion")]
    completed: Completion,
    updated_at: Option<String>,
    #[serde(deserialize_with = "state")]
    deleted: RowState,
}

fn completion<'de, D: Deserializer<'de>>(wire: D) -> Result<Completion, D::Error> {
    let done = bool::deserialize(wire)?.then_some(Completion::Completed);
    Ok(done.unwrap_or(Completion::Reading))
}

fn state<'de, D: Deserializer<'de>>(wire: D) -> Result<RowState, D::Error> {
    let gone = bool::deserialize(wire)?.then_some(RowState::Deleted);
    Ok(gone.unwrap_or(RowState::Live))
}

impl RowWire {
    fn row(self) -> Result<PulledRow, SyncError> {
        let stamp = self.updated_at.as_deref().and_then(Stamp::parse);
        Ok(PulledRow {
            book: BookId::new(&self.book_id).map_err(|_| SyncError::Malformed)?,
            chapter: ChapterId::new(&self.chapter_id).map_err(|_| SyncError::Malformed)?,
            page: self.page_index,
            total_pages: self.total_pages.filter(|total| *total > 0),
            completion: self.completed,
            state: self.deleted,
            stamp: stamp.ok_or(SyncError::NoStamp)?,
        })
    }
}

/// The answer of a body: every row of it can be read, or none is taken.
fn answer(body: &[u8]) -> Result<PullAnswer, SyncError> {
    let wire: AnswerWire = serde_json::from_slice(body).map_err(|_| SyncError::Malformed)?;
    pulled(wire.reading_progress)
}

fn pulled(found: ProgressWire) -> Result<PullAnswer, SyncError> {
    // A cursor is sent back as it came: one of another form would fail every later pull.
    let cursor = match found.cursor {
        None => None,
        Some(text) => Some(Stamp::parse(&text).ok_or(SyncError::Malformed)?),
    };
    Ok(PullAnswer {
        rows: found
            .synced
            .into_iter()
            .map(RowWire::row)
            .collect::<Result<_, _>>()?,
        cursor: cursor.map(|stamp| stamp.as_str().to_owned()),
    })
}

#[derive(Deserialize)]
struct EnvelopeWire {
    data: PushWire,
}

#[derive(Deserialize)]
struct PushWire {
    results: Vec<ResultWire>,
    #[serde(flatten)]
    pulled: ProgressWire,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResultWire {
    index: usize,
    chapter_id: Option<String>,
    status: String,
    progress: Option<RowWire>,
    reason: Option<String>,
}

/// Whether the ids name one chapter: the server writes them in its own case.
fn names(found: &str, sent: &ChapterProgress) -> bool {
    found.eq_ignore_ascii_case(sent.chapter.as_str())
}

impl ResultWire {
    /// The outcome of the row `sent`, which the result has to be of.
    fn outcome(self, sent: &ChapterProgress) -> Result<Outcome, SyncError> {
        let other = self.chapter_id.is_some_and(|found| !names(&found, sent));
        let server = || server_row(self.progress, sent);
        match (other, self.status.as_str()) {
            (false, "accepted") => server().map(Outcome::Accepted),
            (false, "conflict") => server().map(Outcome::Conflict),
            (false, "rejected") => Ok(rejected(self.reason.as_deref())),
            _ => Err(SyncError::Malformed),
        }
    }
}

/// The server's row of a result, which has to be of the row `sent`.
fn server_row(row: Option<RowWire>, sent: &ChapterProgress) -> Result<PulledRow, SyncError> {
    let row = row.filter(|row| names(&row.chapter_id, sent));
    row.ok_or(SyncError::Malformed)?.row()
}

fn rejected(reason: Option<&str>) -> Outcome {
    match reason {
        Some("chapter_not_found") => Outcome::NotFound,
        _ => Outcome::Refused,
    }
}

/// The answer to a push of `rows`: exactly one result for each of them.
fn push_answer(body: &[u8], rows: &[ChapterProgress]) -> Result<PushAnswer, SyncError> {
    let wire: EnvelopeWire = serde_json::from_slice(body).map_err(|_| SyncError::Malformed)?;
    let mut results: Vec<Option<ResultWire>> = rows.iter().map(|_| None).collect();
    for result in wire.data.results {
        let place = results.get_mut(result.index).ok_or(SyncError::Incomplete)?;
        let twice = place.replace(result).map(|_| SyncError::Incomplete);
        twice.map_or(Ok(()), Err)?;
    }
    let outcomes = results
        .into_iter()
        .zip(rows)
        .map(|(result, row)| result.ok_or(SyncError::Incomplete)?.outcome(row));
    Ok(PushAnswer {
        outcomes: outcomes.collect::<Result<_, _>>()?,
        pulled: pulled(wire.data.pulled)?,
    })
}

/// A row as a push sends it: its base when it has one, its total when known, and `completed`
/// when it is.
fn row_of(row: &ChapterProgress) -> Value {
    let mut fields = Map::new();
    let mut set = |name: &str, value: Value| fields.insert(name.to_owned(), value);
    set("chapterId", row.chapter.as_str().into());
    set("bookId", row.book.as_str().into());
    set("pageIndex", row.page.into());
    // Only the end is said: `false` would take back an end another device reached.
    if row.completion == Completion::Completed {
        set("completed", true.into());
    }
    if let Some(total) = row.total_pages.filter(|total| *total > 0) {
        set("totalPages", total.into());
    }
    if let Some(base) = &row.server_stamp {
        set("baseUpdatedAt", base.as_str().into());
    }
    Value::Object(fields)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarkWire {
    chapter_id: Option<String>,
    #[serde(deserialize_with = "marked")]
    success: Marked,
    reason: Option<String>,
}

/// Whether the server took a mark.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Marked {
    Taken,
    Refused,
}

fn marked<'de, D: Deserializer<'de>>(wire: D) -> Result<Marked, D::Error> {
    let taken = bool::deserialize(wire)?.then_some(Marked::Taken);
    Ok(taken.unwrap_or(Marked::Refused))
}

/// The codes of gatuno-manga/api#253: only a temporary failure is worth another try, and so is a
/// refusal with no code or one this build does not know, up to the limit.
fn outcome_of(mark: &MarkWire) -> MarkOutcome {
    if mark.success == Marked::Taken {
        return MarkOutcome::Sent;
    }
    match mark.reason.as_deref() {
        Some("chapter_not_found" | "chapter_forbidden" | "invalid") => MarkOutcome::Dropped,
        _ => MarkOutcome::Refused,
    }
}

fn marks(body: &[u8]) -> Result<BatchAnswer, SyncError> {
    let items: Vec<MarkWire> = serde_json::from_slice(body).map_err(|_| SyncError::Malformed)?;
    let each = items.iter().filter_map(|item| {
        let chapter = ChapterId::new(item.chapter_id.as_deref()?).ok()?;
        Some((chapter, outcome_of(item)))
    });
    Ok(BatchAnswer::Each(each.collect()))
}

/// The status of an answer that refuses the marks: a 4xx that says nothing of the session, of
/// the permissions of the account, of time or of a limit of requests.
const fn refusal(error: HttpError) -> Option<u16> {
    match error {
        HttpError::Status { status, .. }
            if status >= 400 && status < 500 && !matches!(status, 401 | 403 | 408 | 429) =>
        {
            Some(status)
        }
        _ => None,
    }
}

const fn failed(error: HttpError) -> SyncError {
    match error {
        HttpError::Stale => SyncError::Write(WriteError::Stale),
        HttpError::Status {
            status: 429, wait, ..
        } => SyncError::Throttled(wait),
        other => SyncError::Request(other.code()),
    }
}

/// The request scope of the crate's scope.
fn request_scope(scope: &Scope) -> RequestScope {
    let account: Option<UserId> = match scope.user() {
        UserKey::Guest => None,
        UserKey::User(account) => Some(account.clone()),
    };
    RequestScope::new(scope.generation(), account)
}

/// The sync over `gatuno-http`.
#[derive(Debug, Clone)]
pub struct HttpSync {
    http: Arc<Http>,
    gap: Duration,
}

impl HttpSync {
    /// The server over the client.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self {
            http,
            gap: MARK_GAP,
        }
    }

    /// The same with another time between two single marks.
    #[must_use]
    pub const fn paced(mut self, gap: Duration) -> Self {
        self.gap = gap;
        self
    }

    /// A `POST` of the scope's session.
    async fn post(
        &self,
        scope: &Scope,
        (path, body): (&str, Option<Value>),
    ) -> Result<Response, HttpError> {
        let wanted = request_scope(scope);
        let request = self.http.post(path).for_scope(&wanted);
        let request = match body {
            Some(body) => request
                .header("content-type", "application/json")
                .body(body.to_string()),
            None => request,
        };
        request.send().await
    }

    async fn pulled(&self, scope: &Scope, since: Option<&str>) -> Result<PullAnswer, SyncError> {
        let body = Value::Object(cursor(since));
        let response = self.post(scope, (SYNC, Some(body))).await.map_err(failed)?;
        answer(response.body())
    }

    async fn pushed(
        &self,
        scope: &Scope,
        (since, rows): (Option<&str>, &[ChapterProgress]),
    ) -> Result<PushAnswer, SyncError> {
        let mut body = cursor(since);
        let sent = rows.iter().map(row_of).collect();
        body.insert("progress".to_owned(), Value::Array(sent));
        let response = self.post(scope, (PUSH, Some(Value::Object(body)))).await;
        push_answer(response.map_err(failed)?.body(), rows)
    }

    async fn batch(&self, scope: &Scope, chapters: &[ChapterId]) -> Result<BatchAnswer, SyncError> {
        let ids = chapters.iter().map(|each| each.as_str().into()).collect();
        match self.post(scope, (MARKS, Some(Value::Array(ids)))).await {
            Ok(response) => marks(response.body()),
            // The route is missing, not a chapter: a refused chapter is an item of the answer.
            Err(error) => match refusal(error) {
                Some(404) => Ok(BatchAnswer::NoRoute),
                Some(_) => Ok(BatchAnswer::Refused),
                None => Err(failed(error)),
            },
        }
    }

    async fn one(&self, scope: &Scope, chapter: &ChapterId) -> Result<MarkOutcome, SyncError> {
        let path = format!("/chapters/{chapter}/read");
        match self.post(scope, (&path, None)).await {
            Ok(_) => Ok(MarkOutcome::Sent),
            Err(error) => refusal(error)
                .map(|_| MarkOutcome::Refused)
                .ok_or_else(|| failed(error)),
        }
    }
}

fn cursor(since: Option<&str>) -> Map<String, Value> {
    let cursor = since.map(|cursor| ("lastSyncAt".to_owned(), cursor.into()));
    cursor.into_iter().collect()
}

impl SyncServer for HttpSync {
    fn mark_gap(&self) -> Duration {
        self.gap
    }

    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        Box::pin(self.pulled(scope, since))
    }

    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        (since, rows): (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(self.pushed(scope, (since, rows)))
    }

    fn mark_batch<'call>(
        &'call self,
        scope: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        Box::pin(self.batch(scope, chapters))
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        Box::pin(self.one(scope, chapter))
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::ErrorCode;
    use gatuno_http::HttpError;

    use super::refusal;

    const fn answered(status: u16) -> HttpError {
        HttpError::Status {
            status,
            code: ErrorCode::Validation,
            wait: None,
        }
    }

    /// `READ-G6`: a 401 that the refresh did not settle never reaches a mock with no refresh, so
    /// the statuses that count against a mark are said here.
    #[test]
    fn only_a_4xx_about_the_marks_refuses_them() {
        let refusing = [400, 401, 403, 404, 408, 409, 422, 429, 500, 503]
            .map(|status| refusal(answered(status)).is_some());
        let expected = [
            true, false, false, true, false, true, true, false, false, false,
        ];
        assert_eq!(refusing, expected);
    }
}
