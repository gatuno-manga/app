//! A mock of the api that follows its rules for a pushed row.
//!
//! The rules are those of `typeorm-reading-progress.writer.ts` and `reading-progress.service.ts`
//! of v2.7.0, with answers made from the recorded ones: a test changes what it holds, as another
//! device would.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use gatuno_progress::{Completion, RowState};
use gatuno_testkit::wiremock::matchers::method;
use gatuno_testkit::wiremock::{Mock, Request, ResponseTemplate};
use gatuno_testkit::{HttpMock, recorded};
use serde_json::{Value, json};

use super::common::{book, chapter};

/// The stamp of the `second`th write of the server.
#[must_use]
pub fn stamp(second: u32) -> String {
    format!("2026-02-03T04:{:02}:{:02}.000Z", second / 60, second % 60)
}

/// A row as the server keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The page index.
    pub page: u64,
    /// The number of pages, 0 for none.
    pub total: u64,
    /// Reading or read to the end.
    pub completion: Completion,
    /// Its stamp, as the number of the write.
    pub written: u32,
    /// Soft-deleted or not.
    pub state: RowState,
}

/// The batch route of the marks.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Batch {
    /// There.
    #[default]
    Served,
    /// Taken for a chapter id, as up to api v2.7.0.
    Missing,
}

/// How the next request fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server does all of it and the answer is lost.
    LostAnswer,
    /// Refused before anything, with this status.
    Status(u16),
    /// "Too many requests", with the wait in seconds the client is told.
    Throttled(u32),
}

/// What is done while a request is on its way.
pub type Meanwhile = Box<dyn FnOnce(&mut State) + Send>;

/// Does nothing while a request is on its way, to let a later one be the one acted on.
pub fn nothing(_: &mut State) {}

/// What the server holds, and what it is told to do.
#[derive(Default)]
pub struct State {
    /// The rows by chapter id.
    pub rows: BTreeMap<String, Row>,
    clock: u32,
    /// The bodies of the pushes and pulls, and of the marks, in order.
    pub requests: Vec<(String, Value)>,
    /// Chapters the server does not have.
    pub missing: BTreeSet<String>,
    /// Chapters whose row it refuses, and with which reason.
    pub refused: BTreeMap<String, &'static str>,
    /// How the next requests fail.
    pub failures: VecDeque<Failure>,
    /// Run when the next request arrives, before it is answered.
    pub during: VecDeque<Meanwhile>,
    /// The delay of the next answers, in milliseconds.
    pub delays: VecDeque<u64>,
    /// Changes the next push answer.
    pub spoil: Option<fn(&mut Value)>,
    /// The chapters marked read.
    pub marked: BTreeSet<String>,
    /// The reason a mark of a chapter is refused with; `None` for a server without codes.
    pub mark_reasons: BTreeMap<String, Option<&'static str>>,
    /// Chapters on whose marks the server always fails.
    pub broken: BTreeSet<String>,
    /// Whether the server has the batch route (gatuno-manga/api#256).
    pub batch: Batch,
}

impl std::fmt::Debug for State {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("State").finish_non_exhaustive()
    }
}

impl State {
    /// Another device writes the chapter.
    pub fn write(&mut self, number: u32, page: u64) {
        self.clock = self.clock.saturating_add(1);
        let row = Row {
            page,
            total: 10,
            completion: Completion::Reading,
            written: self.clock,
            state: RowState::Live,
        };
        self.rows.insert(text_of(number), row);
    }

    /// Another device writes the row it has changed by `change`.
    ///
    /// # Panics
    /// When the server has no row of the chapter.
    pub fn rewrite(&mut self, number: u32, change: impl FnOnce(&mut Row)) {
        self.clock = self.clock.saturating_add(1);
        let row = self.rows.get_mut(&text_of(number)).expect("row");
        change(row);
        row.written = self.clock;
    }

    /// Another device deletes the progress of the chapter.
    ///
    /// # Panics
    /// When the server has no row of it.
    pub fn delete(&mut self, number: u32) {
        self.clock = self.clock.saturating_add(1);
        let row = self.rows.get_mut(&text_of(number)).expect("row");
        row.state = RowState::Deleted;
        row.written = self.clock;
    }

    fn wire(&self, chapter_id: &str) -> Value {
        let row = &self.rows[chapter_id];
        let body = recorded("progress-sync").expect("recorded");
        let mut wire = body["data"]["results"][0]["progress"].clone();
        wire["chapterId"] = json!(chapter_id);
        wire["bookId"] = json!(book(1).as_str());
        wire["pageIndex"] = json!(row.page);
        wire["totalPages"] = json!(row.total);
        wire["completed"] = json!(row.completion == Completion::Completed);
        wire["updatedAt"] = json!(stamp(row.written));
        wire["deleted"] = json!(row.state == RowState::Deleted);
        wire
    }

    /// Writes the pushed content.
    fn store(&mut self, chapter_id: String, (page, total, completion): (u64, u64, Completion)) {
        self.clock = self.clock.saturating_add(1);
        let row = Row {
            page,
            total,
            completion,
            written: self.clock,
            state: RowState::Live,
        };
        self.rows.insert(chapter_id, row);
    }
}

fn completion_of(completed: &Value) -> Completion {
    let done = completed.as_bool().filter(|done| *done);
    done.map_or(Completion::Reading, |_| Completion::Completed)
}

/// `accept` of the writer of the api.
fn accept(state: &mut State, pushed: &Value) -> &'static str {
    let chapter_id = pushed["chapterId"].as_str().expect("chapterId").to_owned();
    let page = pushed["pageIndex"].as_u64().expect("pageIndex");
    let total = pushed["totalPages"].as_u64();
    let completed = pushed["completed"]
        .as_bool()
        .map(|_| completion_of(&pushed["completed"]));
    let stored = state.rows.get(&chapter_id);
    let base = stored.map(|row| stamp(row.written));
    if base.is_some() && pushed["baseUpdatedAt"].as_str() != base.as_deref() {
        return "conflict";
    }
    let total = total.or_else(|| stored.map(|row| row.total)).unwrap_or(0);
    let completed = completed.or_else(|| stored.map(|row| row.completion));
    let content = (page, total, completed.unwrap_or(Completion::Reading));
    let wanted = (content.0, content.1, content.2, RowState::Live);
    let same = stored.is_some_and(|row| (row.page, row.total, row.completion, row.state) == wanted);
    if !same {
        state.store(chapter_id, content);
    }
    "accepted"
}

/// The result of one pushed row, and the row of it that `synced` has.
fn result_of(state: &mut State, (index, row): (usize, &Value)) -> (Value, Option<Value>) {
    let chapter_id = row["chapterId"].as_str().expect("chapterId").to_owned();
    let missing = state.missing.contains(&chapter_id);
    let refusal = state.refused.get(&chapter_id).copied();
    if let Some(reason) = refusal.or_else(|| missing.then_some("chapter_not_found")) {
        let result = json!({"index": index, "chapterId": chapter_id,
            "status": "rejected", "reason": reason});
        return (result, None);
    }
    let status = accept(state, row);
    let wire = state.wire(&chapter_id);
    let result = json!({"index": index, "chapterId": chapter_id,
        "status": status, "progress": wire});
    (result, Some(wire))
}

/// `syncProgress`: a result per row, and what was stamped at or after the cursor.
fn sync_of(state: &mut State, body: &Value) -> Value {
    let since = body["lastSyncAt"].as_str().map(str::to_owned);
    let pushed = body["progress"].as_array().cloned().unwrap_or_default();
    let each: Vec<(Value, Option<Value>)> = pushed
        .iter()
        .enumerate()
        .map(|row| result_of(state, row))
        .collect();
    let answered: BTreeSet<String> = each
        .iter()
        .filter_map(|(_, wire)| Some(wire.as_ref()?["chapterId"].as_str()?.to_owned()))
        .collect();
    let mut synced = own(&each);
    synced.extend(changed(state, &answered, since.as_deref()));
    let newest = synced.iter().filter_map(|wire| wire["updatedAt"].as_str());
    let cursor = newest.max().map(str::to_owned).or(since);
    let results: Vec<Value> = each.into_iter().map(|(result, _)| result).collect();
    json!({"synced": synced, "conflicts": [], "lastSyncAt": stamp(state.clock),
        "results": results, "cursor": cursor})
}

/// The rows of the accepted results.
fn own(each: &[(Value, Option<Value>)]) -> Vec<Value> {
    let accepted = each
        .iter()
        .filter(|(result, _)| result["status"] == "accepted");
    accepted.filter_map(|(_, wire)| wire.clone()).collect()
}

/// The rows that no result answers and that were stamped at or after `since`.
fn changed(state: &State, answered: &BTreeSet<String>, since: Option<&str>) -> Vec<Value> {
    let others = state.rows.keys().filter(|key| !answered.contains(*key));
    others
        .map(|key| state.wire(key))
        .filter(|wire| wire["updatedAt"].as_str() >= since)
        .collect()
}

/// One item of the answer of the batch.
fn mark(state: &mut State, chapter_id: &str) -> Value {
    let reason = state.mark_reasons.get(chapter_id).copied();
    if reason.is_none() {
        state.marked.insert(chapter_id.to_owned());
    }
    let mut item = json!({"chapterId": chapter_id, "success": reason.is_none()});
    if reason.is_some() {
        item["error"] = json!("refused");
    }
    if let Some(code) = reason.flatten() {
        item["reason"] = json!(code);
    }
    item
}

fn reply(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_json(body)
}

fn pulled(state: &mut State, body: &Value) -> ResponseTemplate {
    let mut whole = recorded("sync-run").expect("recorded");
    whole["readingProgress"] = sync_of(state, body);
    reply(&whole)
}

fn pushed(state: &mut State, body: &Value) -> ResponseTemplate {
    let mut whole = recorded("progress-sync").expect("recorded");
    whole["data"] = sync_of(state, body);
    if let Some(spoil) = state.spoil.take() {
        spoil(&mut whole["data"]);
    }
    reply(&whole)
}

/// Whether the server fails on one of the marks of `ids`.
fn fails_on(state: &State, ids: &[Value]) -> bool {
    let broken = |each: &Value| {
        each.as_str()
            .is_some_and(|text| state.broken.contains(text))
    };
    ids.iter().any(broken)
}

fn batch(state: &mut State, body: &Value) -> ResponseTemplate {
    if state.batch == Batch::Missing {
        let refused = recorded("read-batch").expect("recorded");
        return ResponseTemplate::new(404).set_body_json(refused);
    }
    let ids = body.as_array().expect("ids");
    if fails_on(state, ids) {
        return ResponseTemplate::new(500);
    }
    let each = ids
        .iter()
        .map(|each| mark(state, each.as_str().expect("id")));
    reply(&each.collect())
}

fn single(state: &mut State, path: &str) -> ResponseTemplate {
    let chapter_id = path.split('/').nth(2).expect("chapter").to_owned();
    if state.broken.contains(&chapter_id) {
        return ResponseTemplate::new(500);
    }
    if state.mark_reasons.contains_key(&chapter_id) {
        return ResponseTemplate::new(404);
    }
    state.marked.insert(chapter_id);
    reply(&recorded("read-marked").expect("recorded"))
}

fn answer(state: &mut State, path: &str, body: &Value) -> ResponseTemplate {
    match path {
        "/sync" => pulled(state, body),
        "/users/me/reading-progress/sync" => pushed(state, body),
        "/chapters/batch/read" => batch(state, body),
        _ => single(state, path),
    }
}

fn lost(state: &mut State, path: &str, body: &Value) -> ResponseTemplate {
    drop(answer(state, path, body));
    ResponseTemplate::new(502)
}

fn throttled(wait: u32) -> ResponseTemplate {
    ResponseTemplate::new(429).insert_header("retry-after", wait.to_string().as_str())
}

fn handle(state: &mut State, request: &Request) -> ResponseTemplate {
    let path = request.url.path().to_owned();
    let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
    state.requests.push((path.clone(), body.clone()));
    if let Some(happens) = state.during.pop_front() {
        happens(state);
    }
    let delay = state.delays.pop_front().unwrap_or(0);
    let reply = match state.failures.pop_front() {
        None => answer(state, &path, &body),
        Some(Failure::LostAnswer) => lost(state, &path, &body),
        Some(Failure::Throttled(wait)) => throttled(wait),
        Some(Failure::Status(status)) => ResponseTemplate::new(status),
    };
    reply.set_delay(std::time::Duration::from_millis(delay))
}

/// The id of a chapter of the fixtures as text.
#[must_use]
pub fn text_of(number: u32) -> String {
    chapter(number).as_str().to_owned()
}

/// The mock, mounted on the server of a [`World`].
#[derive(Debug, Clone)]
pub struct Api(Arc<Mutex<State>>);

impl Api {
    /// Mounts an api with no rows and the batch route.
    ///
    /// # Panics
    /// When the mock cannot be reset.
    pub async fn on(server: &HttpMock) -> Self {
        server.reset().await.expect("reset");
        let api = Self(Arc::new(Mutex::new(State::default())));
        let shared = api.clone();
        let handle = move |request: &Request| handle(&mut shared.state(), request);
        Mock::given(method("POST"))
            .respond_with(handle)
            .mount(server.server())
            .await;
        api
    }

    /// What the server holds.
    ///
    /// # Panics
    /// Never: a handler that panicked fails its test first.
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("lock")
    }

    /// The rows of each push, in order.
    #[must_use]
    pub fn pushes(&self) -> Vec<Vec<Value>> {
        let state = self.state();
        let of_push = state
            .requests
            .iter()
            .filter(|(path, _)| path == "/users/me/reading-progress/sync");
        let rows = of_push
            .map(|(_, body)| body["progress"].as_array().cloned().unwrap_or_default())
            .collect();
        drop(state);
        rows
    }

    /// The paths asked since the last [`Api::forget`].
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        let state = self.state();
        state
            .requests
            .iter()
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Forgets the requests made.
    pub fn forget(&self) {
        self.state().requests.clear();
    }

    /// The page the server has of a chapter, `None` for no row or a deleted one.
    #[must_use]
    pub fn page(&self, number: u32) -> Option<u64> {
        let state = self.state();
        let row = state.rows.get(&text_of(number));
        let live = row.filter(|row| row.state == RowState::Live);
        let page = live.map(|row| row.page);
        drop(state);
        page
    }
}
