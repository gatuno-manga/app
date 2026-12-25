//! The task that keeps the state true. It alone reads the stores and publishes: the commands,
//! the loads and the lookups change memory and wake it.

use std::sync::Arc;

use gatuno_content::Chapter;
use gatuno_core::{Ask as Attempt, ErrorCode};
use gatuno_progress::{ChapterProgress, Scope};

use crate::application::loading::{self, Job};
use crate::application::shared::{Data, Shared, Shown, Wanted, locked};
use crate::domain::{
    Ask, Cause, Decision, Details, Evidence, Failure, Inputs, Paging, State, Watcher, decide, rows,
};

/// Starts the first load, then joins again at every change, until the session is not the one the
/// screen was opened in.
pub(super) async fn keep(shared: Arc<Shared>) {
    // Both may wait for a store, so they are not read by the caller of `open`. The watcher is
    // made before the first load reads, so no change falls between the two.
    let scope = shared.ports.readings.scope();
    let mut wake = shared.ports.changes.watch(&shared.book);
    loading::launch(
        &shared,
        &mut locked(&shared.inner),
        Job::Book(Attempt::Saved),
    );
    while join(&shared, &scope) {
        let cause = next_cause(&shared, &mut wake).await;
        take(&shared, cause);
    }
}

/// What failed because the server was gone can succeed when it answers again, and what this device
/// answered in its place can be renewed.
fn take(shared: &Arc<Shared>, cause: Cause) {
    if cause == Cause::Reconnected {
        shared.update(Data::reconnected);
        loading::reconnected(shared);
    }
}

/// Waits for a change of the sources or of the data of the screen.
async fn next_cause(shared: &Shared, wake: &mut Watcher) -> Cause {
    tokio::select! {
        Some(cause) = wake.changed() => cause,
        () = shared.changed.notified() => Cause::Changed,
    }
}

/// Reads the sources and publishes the state, or ends the screen when the session changed.
/// Whether it goes on.
fn join(shared: &Shared, scope: &Scope) -> bool {
    let data = locked(&shared.inner).data.clone();
    let (state, ask) = view(shared, scope, &data);
    // Checked after the reads: what was read for another session is not published.
    let standing = scope.is_current(&shared.ports.readings.scope());
    let mut inner = locked(&shared.inner);
    if !inner.is_open() {
        return false;
    }
    if standing {
        publish(shared, state);
        want(shared, ask, data.round);
    } else {
        publish(
            shared,
            State::Failed(Failure::Code(ErrorCode::SessionEnded)),
        );
        inner.stop();
    }
    drop(inner);
    standing
}

fn publish(shared: &Shared, next: State) {
    let changed = *shared.state.borrow() != next;
    if changed {
        shared.state.send_replace(next);
    }
}

fn want(shared: &Shared, ask: Ask, round: u64) {
    let next = Wanted { ask, round };
    shared.wanted.send_if_modified(|wanted| {
        let changed = *wanted != next;
        *wanted = next;
        changed
    });
}

fn view(shared: &Shared, scope: &Scope, data: &Data) -> (State, Ask) {
    match (&data.book, data.failure) {
        (Some(book), _) => {
            let (details, ask) = details(shared, scope, (data, book));
            (State::Loaded(Box::new(details)), ask)
        }
        (None, Some(failure)) => (State::Failed(failure), Ask::Nothing),
        (None, None) => (State::Loading, Ask::Nothing),
    }
}

fn details(shared: &Shared, scope: &Scope, (data, book): (&Data, &Shown)) -> (Details, Ask) {
    let reads = shared.ports.readings.of_book(scope, &shared.book);
    let downloads = shared.ports.states.of_book(&shared.book);
    let decision = decision(shared, data, reads.progress.first());
    let details = Details {
        book: book.info.clone(),
        book_source: book.source,
        order: data.order,
        chapters: rows(&Inputs {
            chapters: &data.list.chapters,
            reads: &reads,
            downloads: &downloads,
        }),
        chapters_source: data.list.source,
        paging: data.list.paging,
        primary: decision.primary,
    };
    (details, decision.ask)
}

/// The primary action and what to look up for it: nothing while the first page, which can say
/// it, is on its way, and nothing that already failed.
fn decision(shared: &Shared, data: &Data, last: Option<&ChapterProgress>) -> Decision {
    let cached = cached_near(shared, data, last);
    let mut decision = decide(&Evidence {
        last,
        learned: &data.learned,
        listed: &data.list.chapters,
        run: data.list.run(),
        cached: &cached,
    });
    if data.list.paging == Paging::Loading || data.missed.contains_key(&decision.ask) {
        decision.ask = Ask::Nothing;
    }
    decision
}

/// What the cache holds of the chapter read last and of the one after it.
fn cached_near(shared: &Shared, data: &Data, last: Option<&ChapterProgress>) -> Vec<Chapter> {
    let library = &shared.ports.library;
    let Some(row) = last else {
        return Vec::new();
    };
    let own = library.cached_chapter(&row.chapter);
    let kept = own
        .as_ref()
        .and_then(|each| each.neighbours.as_ref())
        .and_then(|each| each.next.as_ref());
    let next = data
        .learned
        .next_of(&row.chapter)
        .or(kept)
        .and_then(|each| library.cached_chapter(each));
    own.into_iter().chain(next).collect()
}
