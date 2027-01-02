//! The transactions of a run: what a request sends, and everything one answer does, all or
//! nothing.

use std::collections::HashSet;

use gatuno_core::ChapterId;
use gatuno_store::rusqlite::{self, Connection};

use super::rows::{self, ReadAt};
use crate::domain::{
    Again, Answered, Applied, ChapterProgress, ChapterRef, Elsewhere, MarkOutcome, Merge, Outcome,
    Prepared, PulledRow, ReadMark, Sent, UserKey, Write, adopted, merge, settle,
};

/// The rows of `chapters` that wait and the cursor, their content noted down.
pub(super) fn prepare(
    connection: &Connection,
    user: &UserKey,
    chapters: &[ChapterId],
) -> rusqlite::Result<Prepared> {
    let transaction = connection.unchecked_transaction()?;
    let mut prepared = Prepared {
        since: rows::cursor(&transaction, user)?,
        ..Prepared::default()
    };
    let mut waiting: Vec<ChapterProgress> = rows::unsynced(&transaction, user)?;
    prepared.waiting = waiting.iter().map(|row| row.chapter.clone()).collect();
    let asked: HashSet<&ChapterId> = chapters.iter().collect();
    waiting.retain(|row| asked.contains(&row.chapter));
    for row in &waiting {
        let new = rows::note_sent(&transaction, user, row)?;
        prepared
            .noted
            .extend(new.then(|| (row.chapter.clone(), row.revision)));
    }
    prepared.rows = waiting;
    transaction.commit()?;
    Ok(prepared)
}

pub(super) fn forget_unsent(
    connection: &Connection,
    user: &UserKey,
    prepared: &Prepared,
) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    for (chapter, revision) in &prepared.noted {
        rows::forget_push(&transaction, user, (chapter, *revision))?;
    }
    transaction.commit()
}

/// Applies an answer for the account `user`.
pub(super) fn apply(
    connection: &Connection,
    user: &UserKey,
    answered: &Answered,
) -> rusqlite::Result<Applied> {
    let transaction = connection.unchecked_transaction()?;
    let mut applied = Applied::default();
    let asked = gatuno_content::adapters::list_requests(&transaction)?;
    // The rows sent first: what was pulled with them may repeat their new stamps.
    for (sent, outcome) in &answered.pushed {
        settle_row((&transaction, user, asked), (sent, outcome), &mut applied)?;
    }
    let fetched = &answered.pull;
    // The oldest first, so that the recent order of the rows follows the one of the server.
    let mut pulled: Vec<&PulledRow> = fetched.answer.rows.iter().collect();
    pulled.sort_by(|one, other| one.stamp.as_str().cmp(other.stamp.as_str()));
    for row in pulled {
        store((&transaction, user), row, &mut applied)?;
    }
    adopt(&transaction, user, &mut applied)?;
    // Another pull that stored meanwhile moved the cursor: its place stays.
    if let Some(next) = &fetched.answer.cursor
        && rows::cursor(&transaction, user)? == fetched.since
    {
        rows::put_cursor(&transaction, user, next)?;
    }
    transaction.commit()?;
    Ok(applied)
}

/// The store of a transaction, the account, and the list requests made by now.
type Account<'open> = (&'open Connection, &'open UserKey, u64);

fn settle_row(
    (connection, user, asked): Account<'_>,
    (sent, outcome): (&Sent, &Outcome),
    applied: &mut Applied,
) -> rusqlite::Result<()> {
    let chapter = &sent.row.chapter;
    let current = rows::find_own(connection, user, chapter)?;
    let earlier = rows::unanswered(connection, user, chapter)?;
    let settled = settle(current.as_ref(), (sent, &earlier), outcome);
    applied.changed = applied
        .changed
        .saturating_add(usize::from(settled.write != Write::Keep));
    write((connection, user, asked), chapter, &settled.write)?;
    // A refused row says nothing of what the server has, so the earlier notes stay; the push that
    // was refused wrote nothing, so its own note goes.
    match outcome {
        Outcome::Refused => rows::forget_push(connection, user, (chapter, sent.row.revision))?,
        _ => rows::forget_sent(connection, user, chapter)?,
    }
    if matches!(outcome, Outcome::Accepted(_) | Outcome::Conflict(_)) {
        applied.answered.insert(chapter.clone());
    }
    if matches!(outcome, Outcome::Accepted(_)) {
        applied.accepted.insert(chapter.clone());
    }
    if settled.again == Again::Queue {
        applied.again.push(chapter.clone());
    }
    let news = settled.news.map(|told| (chapter.clone(), told));
    applied.news.extend(news);
    Ok(())
}

fn write(
    (connection, user, asked): Account<'_>,
    chapter: &ChapterId,
    write: &Write,
) -> rusqlite::Result<()> {
    match write {
        Write::Keep => Ok(()),
        Write::Update(row) => rows::acknowledge(connection, user, (row, asked)),
        Write::Replace(row) => {
            rows::put(connection, user, (row, ReadAt::Stamp))?;
            rows::forget_deleted(connection, user, chapter)
        }
        Write::Remove(stamp) => {
            rows::put_deleted(connection, (user, chapter), stamp.as_str())?;
            rows::remove(connection, user, chapter).map(drop)
        }
        // A row that waits has its base in itself, so nothing else of it is left behind.
        Write::Drop => rows::remove(connection, user, chapter).map(drop),
    }
}

/// What a pulled row tells a reader, also of a row that waits and is not replaced: its reader
/// does not have it.
fn news_of(
    pulled: &PulledRow,
    (local, base): (Option<&ChapterProgress>, Option<&str>),
) -> Option<(ChapterId, Elsewhere)> {
    let told = Elsewhere::of(pulled);
    let news = pulled.stamp.is_newer_than(base) && told.differs_from(local);
    news.then(|| (pulled.chapter.clone(), told))
}

fn store(
    (connection, user): (&Connection, &UserKey),
    pulled: &PulledRow,
    applied: &mut Applied,
) -> rusqlite::Result<()> {
    let chapter = &pulled.chapter;
    let local = rows::find_own(connection, user, chapter)?;
    let deleted = rows::deleted_stamp(connection, user, chapter)?;
    let base = local
        .as_ref()
        .map_or(deleted.as_deref(), |row| row.server_stamp.as_deref());
    applied.news.extend(news_of(pulled, (local.as_ref(), base)));
    match merge(local.as_ref(), deleted.as_deref(), pulled) {
        Merge::Keep => Ok(()),
        Merge::Store(row) => {
            rows::put(connection, user, (&row, ReadAt::Stamp))?;
            rows::forget_deleted(connection, user, chapter)?;
            applied.changed = applied.changed.saturating_add(1);
            Ok(())
        }
        Merge::Remove(stamp) => {
            rows::put_deleted(connection, (user, chapter), stamp.as_str())?;
            applied.changed = applied
                .changed
                .saturating_add(usize::from(rows::remove(connection, user, chapter)?));
            Ok(())
        }
    }
}

/// Gives the guest's rows to the account where it has none, and every read mark; drops the rest.
fn adopt(connection: &Connection, user: &UserKey, applied: &mut Applied) -> rusqlite::Result<()> {
    let guest_rows = rows::guest_rows(connection)?;
    let guest_marks = rows::guest_marks(connection)?;
    for guest in &guest_rows {
        applied.adopted.extend(adopt_row(connection, user, guest)?);
    }
    for guest in &guest_marks {
        adopt_mark(connection, user, guest)?;
    }
    rows::drop_guest(connection)?;
    applied.changed = applied
        .changed
        .saturating_add(guest_rows.len())
        .saturating_add(guest_marks.len());
    Ok(())
}

/// A chapter the account has a row of, a deleted one included, keeps it. The chapter that was
/// adopted, if it was.
fn adopt_row(
    connection: &Connection,
    user: &UserKey,
    guest: &ChapterProgress,
) -> rusqlite::Result<Option<ChapterId>> {
    let chapter = &guest.chapter;
    let taken = rows::find_own(connection, user, chapter)?.is_some()
        || rows::deleted_stamp(connection, user, chapter)?.is_some();
    let Some(row) = adopted(guest).filter(|_| !taken) else {
        return Ok(None);
    };
    rows::move_to(connection, user, &row)?;
    Ok(Some(row.chapter))
}

fn adopt_mark(connection: &Connection, user: &UserKey, guest: &ReadMark) -> rusqlite::Result<()> {
    let own = rows::find_mark(connection, user, &guest.chapter)?;
    let chapter = ChapterRef {
        book: guest.book.clone(),
        chapter: guest.chapter.clone(),
    };
    rows::put_mark(connection, user, &ReadMark::after(own.as_ref(), &chapter))
}

/// Stores what the server did with each mark that is still as it was sent.
pub(super) fn marks(
    connection: &Connection,
    user: &UserKey,
    outcomes: &[(ReadMark, MarkOutcome)],
) -> rusqlite::Result<bool> {
    let transaction = connection.unchecked_transaction()?;
    let asked = gatuno_content::adapters::list_requests(&transaction)?;
    let stored = |(mark, outcome): &(ReadMark, MarkOutcome)| match outcome {
        MarkOutcome::Sent => rows::mark_sent(&transaction, user, (mark, asked)),
        MarkOutcome::Dropped => rows::mark_dropped(&transaction, user, mark),
        MarkOutcome::Refused => rows::mark_refused(&transaction, user, mark),
    };
    let changed = outcomes
        .iter()
        .map(stored)
        .sum::<rusqlite::Result<usize>>()?;
    transaction.commit()?;
    Ok(changed > 0)
}
