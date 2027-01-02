//! `POST /sync` with nothing to send, read from `gatuno-manga/api` v2.7.0
//! (`sync.controller.ts`, `process-sync.use-case.ts`, `reading-progress.service.ts`). The answer
//! is bare, with no `data` envelope: `{readingProgress: {synced, conflicts, lastSyncAt, results,
//! cursor}, savedPages, comments, syncedAt}`. `synced` has every row of the user stamped at or
//! after `lastSyncAt`, deleted ones included and with no limit; only it and `cursor` are read. A
//! recorded answer is `crates/testkit/recorded/sync-run.json`.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId, RequestScope, UserId};
use gatuno_http::{Http, HttpError};
use serde::{Deserialize, Deserializer};

use crate::domain::{
    Completion, PullAnswer, PullError, PullFuture, PulledRow, RowState, Scope, Stamp, SyncServer,
    UserKey, WriteError,
};

const SYNC: &str = "/sync";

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
    fn row(self) -> Result<PulledRow, PullError> {
        let stamp = self.updated_at.as_deref().and_then(Stamp::parse);
        Ok(PulledRow {
            book: BookId::new(&self.book_id).map_err(|_| PullError::Malformed)?,
            chapter: ChapterId::new(&self.chapter_id).map_err(|_| PullError::Malformed)?,
            page: self.page_index,
            total_pages: self.total_pages.filter(|total| *total > 0),
            completion: self.completed,
            state: self.deleted,
            stamp: stamp.ok_or(PullError::NoStamp)?,
        })
    }
}

/// The answer of a body: every row of it can be read, or none is taken.
fn answer(body: &[u8]) -> Result<PullAnswer, PullError> {
    let wire: AnswerWire = serde_json::from_slice(body).map_err(|_| PullError::Malformed)?;
    let found = wire.reading_progress;
    // A cursor is sent back as it came: one of another form would fail every later pull.
    let cursor = match found.cursor {
        None => None,
        Some(text) => Some(Stamp::parse(&text).ok_or(PullError::Malformed)?),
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

const fn failed(error: HttpError) -> PullError {
    match error {
        HttpError::Stale => PullError::Write(WriteError::Stale),
        other => PullError::Request(other.code()),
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
}

impl HttpSync {
    /// The server over the client.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }

    async fn request(&self, scope: &Scope, since: Option<&str>) -> Result<PullAnswer, PullError> {
        let cursor = since.map(|cursor| ("lastSyncAt".to_owned(), cursor.into()));
        let body: serde_json::Map<String, serde_json::Value> = cursor.into_iter().collect();
        let wanted = request_scope(scope);
        let request = self.http.post(SYNC).for_scope(&wanted);
        let request = request.header("content-type", "application/json");
        let body = serde_json::Value::Object(body).to_string();
        let response = request.body(body).send().await.map_err(failed)?;
        answer(response.body())
    }
}

impl SyncServer for HttpSync {
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> PullFuture<'call> {
        Box::pin(self.request(scope, since))
    }
}
