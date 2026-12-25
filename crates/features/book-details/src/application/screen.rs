//! The object of the book details screen.

use std::sync::{Arc, Mutex};

use gatuno_content::Order;
use gatuno_core::BookId;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::application::loading::{self, Job};
use crate::application::shared::{Inner, List, Phase, Ports, Shared, locked, publish};
use crate::domain::{Paging, State};

/// One book details screen. Dropping it closes it.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
}

impl Screen {
    /// The screen of `book`, loading at once on `runtime`. It returns with [`State::Loading`],
    /// before any I/O: the load, and the watches of `content`, `progress` and `downloads`, run on
    /// a task. A guest can open it.
    #[must_use]
    pub fn open(ports: Ports, runtime: &Handle, book: BookId) -> Self {
        let scope = ports.readings.scope();
        let inner = Inner {
            phase: Phase::Open,
            generation: 0,
            order: Order::Asc,
            book: None,
            failure: None,
            list: List::empty(),
            loader: None,
            watcher: None,
        };
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            book,
            scope,
            state: watch::Sender::new(State::Loading),
            inner: Mutex::new(inner),
        });
        let task = runtime.spawn(loading::watch(Arc::clone(&shared)));
        locked(&shared.inner).watcher = Some(task);
        Self { shared }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.state.subscribe()
    }

    /// The "load more" command (`BOOK-C14`): appends the next page of chapters. It does
    /// nothing unless the server has more and no page is being fetched.
    pub fn load_more(&self) {
        more(&self.shared);
    }

    /// The "switch order" command (`BOOK-C14`): fetches the list again from the start in
    /// `order`. It does nothing when the list already has that order.
    pub fn set_order(&self, order: Order) {
        reorder(&self.shared, order);
    }

    /// The Retry command (`BOOK-R3`, `BOOK-G5`): loads the book again after a failure, or the
    /// chapters from the start after a failed page or an offline list.
    pub fn retry(&self) {
        again(&self.shared);
    }

    /// Closes the object: ends its watches and its loads, and makes every later command do
    /// nothing. The state stays at what it was.
    pub fn close(&self) {
        locked(&self.shared.inner).stop();
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}

/// Fetches the list again from the start.
fn restart_list(shared: &Arc<Shared>, inner: &mut Inner) {
    inner.list = List::empty();
    loading::launch(shared, inner, Job::Page(None));
    publish(shared, inner);
}

fn more(shared: &Arc<Shared>) {
    let mut inner = locked(&shared.inner);
    let cursor = inner.list.cursor.clone();
    if !inner.is_open() || inner.list.paging != Paging::More || cursor.is_none() {
        return;
    }
    inner.list.paging = Paging::LoadingMore;
    loading::launch(shared, &mut inner, Job::Page(cursor));
    publish(shared, &mut inner);
    drop(inner);
}

fn reorder(shared: &Arc<Shared>, order: Order) {
    let mut inner = locked(&shared.inner);
    if !inner.is_open() || inner.order == order {
        return;
    }
    inner.order = order;
    // Before the book is read the first page has not been asked for: it will use the order.
    if inner.book.is_some() {
        restart_list(shared, &mut inner);
    }
}

fn again(shared: &Arc<Shared>) {
    let mut inner = locked(&shared.inner);
    let paging = inner.list.paging;
    if !inner.is_open() {
        return;
    }
    if inner.book.is_none() {
        inner.failure = None;
        loading::launch(shared, &mut inner, Job::Book);
        publish(shared, &mut inner);
    } else if matches!(paging, Paging::Failed(_) | Paging::Cached) {
        restart_list(shared, &mut inner);
    }
    drop(inner);
}
