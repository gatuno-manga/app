//! A model of the api for the randomised test: the rules of the writer of v2.7.0 for a pushed
//! row, what a pull answers, and the read marks.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use gatuno_core::ChapterId;
use gatuno_progress::{
    BatchAnswer, ChapterProgress, Completion, MarkOutcome, Outcome, PullAnswer, PulledRow,
    PushAnswer, RowState, Stamp,
};

use super::common::{book, chapter};

/// The chapters whose rows are checked.
pub const CHAPTERS: u32 = 3;

/// The first of the chapters that only make a push longer than a request.
pub const FILLERS: u32 = 1000;

/// The id of a chapter of the test.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn chapter_of(number: u32) -> ChapterId {
    let filler = || {
        let text = format!("123e4567-e89b-12d3-a456-42661418{number:04}");
        ChapterId::new(&text).expect("id")
    };
    let small = (number < FILLERS).then(|| chapter(number));
    small.unwrap_or_else(filler)
}

/// The number of a chapter of the test.
#[must_use]
pub fn number_of(wanted: &ChapterId) -> u32 {
    let small = (0..CHAPTERS).find(|number| chapter(*number) == *wanted);
    let text = wanted.as_str();
    let digits = text.get(text.len().saturating_sub(4)..).unwrap_or_default();
    small.unwrap_or_else(|| digits.parse().unwrap_or(FILLERS))
}

/// The stamp of the `number`th write.
///
/// # Panics
/// Never: the text is a stamp.
#[must_use]
pub fn stamp(number: u64) -> Stamp {
    let (hours, minutes) = (number / 3600, number / 60 % 60);
    let text = format!("2026-02-03T{hours:02}:{minutes:02}:{:02}.000Z", number % 60);
    Stamp::parse(&text).expect("stamp")
}

/// A row of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The page.
    pub page: u32,
    /// The number of pages.
    pub total: Option<u32>,
    /// Reading or completed.
    pub completion: Completion,
    /// Live or soft-deleted.
    pub state: RowState,
    /// The write that left it so.
    pub written: u64,
    /// The device that made that write.
    pub writer: usize,
}

impl Row {
    /// The row as it is answered.
    #[must_use]
    pub fn wire(&self, number: u32) -> PulledRow {
        PulledRow {
            book: book(1),
            chapter: chapter_of(number),
            page: self.page,
            total_pages: self.total,
            completion: self.completion,
            state: self.state,
            stamp: stamp(self.written),
        }
    }
}

/// How the server refuses a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// With a code that says for ever.
    Never,
    /// With no code.
    Again,
    /// With a 5xx, of the whole request.
    Failure,
}

/// The batch route.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Served.
    #[default]
    Served,
    /// Answers 404.
    Missing,
}

/// Whether the readers of a sequence register their chapter, as they will with #943.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Readers {
    /// They do: a conflict of theirs is sent again over the server's row, by design.
    #[default]
    Follow,
    /// They do not: nothing writes over a row its device never had, but an opening.
    Alone,
}

/// A page a device pushed of a chapter of a user.
type Pushed = (usize, usize, u32, u32);

/// What the server holds and what the test knows of the moves.
#[derive(Debug, Default)]
pub struct Server {
    /// Counts the writes.
    pub clock: u64,
    /// By (user, chapter).
    pub rows: BTreeMap<(usize, u32), Row>,
    /// The marks it has.
    pub marks: BTreeSet<(usize, u32)>,
    /// The marks it refused at least once.
    pub refused: BTreeSet<(usize, u32)>,
    /// Chapters it does not have.
    pub missing: BTreeSet<u32>,
    /// Chapters whose row it refuses as invalid.
    pub invalid: BTreeSet<u32>,
    /// Chapters whose mark it refuses.
    pub refusals: BTreeMap<u32, Refusal>,
    /// The batch route.
    pub route: Route,
    /// Every (user, chapter, page) a user chose.
    pub chosen: BTreeSet<(usize, u32, u32)>,
    /// The latest page chosen on a device that no request carried, by (device, user, chapter).
    pub unsent: HashMap<(usize, usize, u32), u32>,
    /// Rows and marks that requests carried.
    pub carried: usize,
    /// How the readers of the sequence are.
    pub readers: Readers,
    /// The stamps each device stored as the server's position.
    pub had: BTreeSet<(usize, String)>,
    /// Every page pushed that may have arrived.
    pub pushed: BTreeSet<Pushed>,
    /// Those pushed with an end or a base.
    pub firm: BTreeSet<Pushed>,
    /// What must never happen.
    pub violations: BTreeSet<String>,
}

impl Server {
    /// Writes a row as it is given, stamped now.
    pub fn write(&mut self, key: (usize, u32), row: &Row) -> Row {
        self.clock = self.clock.saturating_add(1);
        let written = Row {
            written: self.clock,
            ..row.clone()
        };
        self.rows.insert(key, written.clone());
        written
    }

    /// A push of `rows`: a result per row and what was stamped at or after `since`.
    pub fn push(
        &mut self,
        who: (usize, usize),
        (since, rows): (Option<&str>, &[ChapterProgress]),
    ) -> PushAnswer {
        let outcomes: Vec<Outcome> = rows.iter().map(|row| outcome(self, who, row)).collect();
        let answered: BTreeSet<u32> = outcomes.iter().filter_map(answered).collect();
        let mut pulled = self.changed(who.1, (since, &answered));
        pulled.extend(outcomes.iter().filter_map(accepted));
        PushAnswer {
            pulled: answer(pulled, since),
            outcomes,
        }
    }

    /// The rows of `user` stamped at or after `since` that no result answers.
    fn changed(
        &self,
        user: usize,
        (since, answered): (Option<&str>, &BTreeSet<u32>),
    ) -> Vec<PulledRow> {
        let of_user = self.rows.iter().filter(|((owner, _), _)| *owner == user);
        let others = of_user.filter(|((_, number), _)| !answered.contains(number));
        let newer = others
            .filter(|(_, row)| since.is_none_or(|since| stamp(row.written).as_str() >= since));
        newer.map(|((_, number), row)| row.wire(*number)).collect()
    }

    /// A pull.
    #[must_use]
    pub fn pull(&self, user: usize, since: Option<&str>) -> PullAnswer {
        answer(self.changed(user, (since, &BTreeSet::new())), since)
    }

    /// Whether a mark of `ids` makes the server fail.
    #[must_use]
    pub fn fails_on(&self, ids: &[ChapterId]) -> bool {
        let failing = |wanted: &ChapterId| self.refusals.get(&number_of(wanted));
        ids.iter()
            .any(|each| failing(each) == Some(&Refusal::Failure))
    }
}

/// Deletes the live row of `key`, if there is one.
pub fn delete(server: &mut Server, key: (usize, u32)) {
    let live = server
        .rows
        .get(&key)
        .filter(|row| row.state == RowState::Live);
    if let Some(row) = live.cloned() {
        let gone = Row {
            state: RowState::Deleted,
            ..row
        };
        server.write(key, &gone);
    }
}

/// Whether `device` may write over the row `over`: one it wrote or had, one it pushed the page
/// of itself (the app's own save), or an opening, which holds no place.
fn may_write(server: &Server, (device, user): (usize, usize), (number, over): (u32, &Row)) -> bool {
    let place = (device, user, number, over.page);
    let opening = over.page == 0 && over.completion == Completion::Reading;
    let reading = over.completion == Completion::Reading;
    // A push that did not say `completed` left whatever the server had, but for the opening one.
    let any_end = reading || over.page > 0;
    let own = server.firm.contains(&place) || (any_end && server.pushed.contains(&place));
    let had = (device, stamp(over.written).as_str().to_owned());
    let followed = server.readers == Readers::Follow;
    let deleted = over.state == RowState::Deleted;
    followed || deleted || opening || own || over.writer == device || server.had.contains(&had)
}

/// Writes `row` for `device` over what is stored, noting a write it may not make.
fn overwrite(
    server: &mut Server,
    (device, user): (usize, usize),
    (number, stored, row): (u32, Option<&Row>, Row),
) -> Row {
    let over = stored.filter(|over| !may_write(server, (device, user), (number, over)));
    let found = over.map(|over| format!("device {device} wrote over what it never had: {over:?}"));
    server.violations.extend(found);
    let written = Row {
        writer: device,
        ..row
    };
    server.write((user, number), &written)
}

/// `accept` of the writer: the row pushed by `user`.
fn accept(server: &mut Server, who: (usize, usize), pushed: &ChapterProgress) -> Outcome {
    let user = who.1;
    let number = number_of(&pushed.chapter);
    let stored = server.rows.get(&(user, number)).cloned();
    let base = pushed.server_stamp.as_deref();
    let stale = stored
        .as_ref()
        .filter(|row| base != Some(stamp(row.written).as_str()));
    if let Some(row) = stale {
        return Outcome::Conflict(row.wire(number));
    }
    let row = merged(stored.as_ref(), pushed);
    let same = stored.clone().filter(|stored| *stored == row);
    let row = same.unwrap_or_else(|| overwrite(server, who, (number, stored.as_ref(), row)));
    Outcome::Accepted(row.wire(number))
}

/// Notes the rows a device pushes and keeps notes of, delivered or not: a row of the server equal
/// to it is its own save from then on (`SYNC-C15`).
pub fn keeps_notes(server: &mut Server, (device, user): (usize, usize), rows: &[ChapterProgress]) {
    for row in rows {
        let place = (device, user, number_of(&row.chapter), row.page);
        server.pushed.insert(place);
        let ended = row.completion == Completion::Completed;
        let firm = ended || row.server_stamp.is_some();
        server.firm.extend(firm.then_some(place));
    }
}

/// The outcome of one pushed row, with what the test notes of it.
fn outcome(server: &mut Server, who: (usize, usize), row: &ChapterProgress) -> Outcome {
    let number = number_of(&row.chapter);
    server.carried = server.carried.saturating_add(1);
    note(server, who, row);
    let missing = server
        .missing
        .contains(&number)
        .then_some(Outcome::NotFound);
    let invalid = server.invalid.contains(&number).then_some(Outcome::Refused);
    let refused = missing.or(invalid);
    refused.unwrap_or_else(|| accept(server, who, row))
}

fn note(server: &mut Server, (device, user): (usize, usize), row: &ChapterProgress) {
    let number = number_of(&row.chapter);
    // A guest's page may become any account's by adoption; no other page crosses users.
    let chose = |owner| server.chosen.contains(&(owner, number, row.page));
    let chosen = number >= FILLERS || chose(user) || chose(0);
    let found = format!(
        "never chosen: user {user} chapter {number} page {}",
        row.page
    );
    server.violations.extend((!chosen).then_some(found));
    let key = (device, user, number);
    if server.unsent.get(&key) == Some(&row.page) {
        server.unsent.remove(&key);
    }
}

/// The outcome of one mark of `user`.
pub fn mark(server: &mut Server, user: usize, wanted: &ChapterId) -> MarkOutcome {
    let number = number_of(wanted);
    server.carried = server.carried.saturating_add(1);
    let refusal = server.refusals.get(&number).copied();
    let Some(refusal) = refusal else {
        server.marks.insert((user, number));
        return MarkOutcome::Sent;
    };
    server.refused.insert((user, number));
    let never = (refusal == Refusal::Never).then_some(MarkOutcome::Dropped);
    never.unwrap_or(MarkOutcome::Refused)
}

/// A batch of marks of `user`.
pub fn batch(server: &mut Server, user: usize, ids: &[ChapterId]) -> BatchAnswer {
    let has_route = server.route == Route::Served;
    let each = has_route.then(|| {
        ids.iter()
            .map(|each| (each.clone(), mark(server, user, each)))
    });
    each.map_or(BatchAnswer::NoRoute, |each| {
        BatchAnswer::Each(each.collect())
    })
}

/// The content the writer stores: `completed` left out keeps the stored one.
fn merged(stored: Option<&Row>, pushed: &ChapterProgress) -> Row {
    let ended = [Some(pushed.completion), stored.map(|row| row.completion)];
    let completed = ended.contains(&Some(Completion::Completed));
    let completion = completed.then_some(Completion::Completed);
    let total = pushed
        .total_pages
        .or_else(|| stored.and_then(|row| row.total));
    Row {
        page: pushed.page,
        total,
        completion: completion.unwrap_or(Completion::Reading),
        state: RowState::Live,
        written: stored.map_or(0, |row| row.written),
        writer: stored.map_or(0, |row| row.writer),
    }
}

fn answered(outcome: &Outcome) -> Option<u32> {
    match outcome {
        Outcome::Accepted(row) | Outcome::Conflict(row) => Some(number_of(&row.chapter)),
        Outcome::NotFound | Outcome::Refused => None,
    }
}

fn accepted(outcome: &Outcome) -> Option<PulledRow> {
    match outcome {
        Outcome::Accepted(row) => Some(row.clone()),
        _ => None,
    }
}

fn answer(rows: Vec<PulledRow>, since: Option<&str>) -> PullAnswer {
    let newest = rows.iter().map(|row| row.stamp.as_str().to_owned()).max();
    PullAnswer {
        cursor: newest.or_else(|| since.map(str::to_owned)),
        rows,
    }
}
