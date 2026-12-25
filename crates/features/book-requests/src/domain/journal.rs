//! The requests this process created, for the answers that were on their way meanwhile.
//!
//! A page asked for before a creation does not hold the new request, and may arrive after it.
//! Whoever replaces a list with such a page, the screen or the cache, puts back what was created
//! since the page was asked for.

use std::sync::{Mutex, MutexGuard, PoisonError};

use gatuno_core::RequestScope;

use crate::domain::BookRequest;

/// A point in the journal: what was recorded before it is in any answer asked for after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark(u64);

#[derive(Debug)]
struct Entry {
    mark: Mark,
    scope: RequestScope,
    request: BookRequest,
}

#[derive(Debug)]
struct Records {
    next: Mark,
    entries: Vec<Entry>,
}

/// What was created in this process by the user of the last scope that created something.
#[derive(Debug)]
pub struct Journal {
    records: Mutex<Records>,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            records: Mutex::new(Records {
                next: Mark(0),
                entries: Vec::new(),
            }),
        }
    }
}

impl Journal {
    fn hold(&self) -> MutexGuard<'_, Records> {
        self.records.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The point now. Take it before asking for a page.
    #[must_use]
    pub fn mark(&self) -> Mark {
        self.hold().next
    }

    /// Records a request created under `scope`. Record it before it is shown or stored.
    pub fn record(&self, scope: &RequestScope, request: &BookRequest) {
        let mut records = self.hold();
        let mark = records.next;
        records.next = Mark(mark.0.saturating_add(1));
        records.entries.retain(|entry| entry.scope == *scope);
        records.entries.push(Entry {
            mark,
            scope: scope.clone(),
            request: request.clone(),
        });
    }

    /// `requests`, asked for at `since` under `scope`, with the ones created after that and not
    /// in it on top, the newest first.
    #[must_use]
    pub fn complete(
        &self,
        (scope, since): (&RequestScope, Mark),
        requests: Vec<BookRequest>,
    ) -> Vec<BookRequest> {
        let records = self.hold();
        let created = records.entries.iter().rev();
        let mut all: Vec<BookRequest> = created
            .filter(|entry| entry.mark >= since && entry.scope == *scope)
            .filter(|entry| !holds(&requests, &entry.request))
            .map(|entry| entry.request.clone())
            .collect();
        drop(records);
        all.extend(requests);
        all
    }
}

fn holds(requests: &[BookRequest], request: &BookRequest) -> bool {
    let mut ids = requests.iter().map(|held| &held.request_id);
    ids.any(|held| *held == request.request_id)
}
