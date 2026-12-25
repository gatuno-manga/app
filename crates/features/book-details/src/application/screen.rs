//! The object of the book details screen.

use std::sync::{Arc, Mutex};

use gatuno_content::Order;
use gatuno_core::{Ask, BookId};
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};

use crate::application::list::List;
use crate::application::loading::{self, Job};
use crate::application::shared::{Inner, Ports, Shared, Wanted, locked};
use crate::application::{joining, resolving};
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
        let (wanted, wishes) = watch::channel(Wanted::default());
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            book,
            state: watch::Sender::new(State::Loading),
            inner: Mutex::new(Inner::new()),
            changed: Notify::new(),
            wanted,
        });
        // Held while the tasks start, so none ends the screen before its handle is kept.
        let mut inner = locked(&shared.inner);
        inner.joiner = Some(runtime.spawn(joining::keep(Arc::clone(&shared))));
        inner.resolver = Some(runtime.spawn(resolving::resolve(Arc::clone(&shared), wishes)));
        drop(inner);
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

    /// The Retry command (`BOOK-R3`, `BOOK-G5`): loads the book again after a failure, the page
    /// alone that got no answer, or the chapters from the start after an error of the server or an
    /// offline list; else a book that is the saved copy. Whatever the list says, it
    /// asks again for what the primary action misses. It asks the server also while that is known
    /// to be away.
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

// The commands run on the main thread: they change memory and start tasks, and the joiner
// publishes what they changed.

/// Fetches the list again from the start.
fn restart_list(shared: &Arc<Shared>, inner: &mut Inner, ask: Ask) {
    inner.data.list = List::empty();
    loading::launch(shared, inner, Job::Page(None, ask));
}

fn more(shared: &Arc<Shared>) {
    let mut inner = locked(&shared.inner);
    let cursor = inner.data.list.cursor.clone();
    if !inner.is_open() || inner.data.list.paging != Paging::More || cursor.is_none() {
        return;
    }
    inner.data.list.paging = Paging::LoadingMore;
    loading::launch(shared, &mut inner, Job::Page(cursor, Ask::Saved));
    drop(inner);
    shared.changed.notify_one();
}

fn reorder(shared: &Arc<Shared>, order: Order) {
    let mut inner = locked(&shared.inner);
    if !inner.is_open() || inner.data.order == order {
        return;
    }
    inner.data.order = order;
    // Before the book is read the first page has not been asked for: it will use the order.
    if inner.data.book.is_some() {
        restart_list(shared, &mut inner, Ask::Saved);
    }
    drop(inner);
    shared.changed.notify_one();
}

fn again(shared: &Arc<Shared>) {
    let mut inner = locked(&shared.inner);
    if !inner.is_open() {
        return;
    }
    inner.data.rearm();
    Arc::make_mut(&mut inner.data.learned).refresh();
    if inner.data.failure.take().is_some() {
        loading::launch(shared, &mut inner, Job::Book(Ask::Server));
    } else if let Some(page) = loading::unanswered_page(&mut inner.data, Ask::Server) {
        loading::launch(shared, &mut inner, page);
    } else if matches!(inner.data.list.paging, Paging::Failed(_) | Paging::Cached) {
        restart_list(shared, &mut inner, Ask::Server);
    } else if inner.loader.is_none() && loading::is_book_saved(&inner.data) {
        loading::launch(shared, &mut inner, Job::Renew);
    }
    drop(inner);
    shared.changed.notify_one();
}
