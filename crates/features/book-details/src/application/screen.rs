//! The object of the book details screen.

use std::sync::{Arc, Mutex};

use gatuno_content::Order;
use gatuno_core::{Ask, BookId, ChapterId, UserId};
use gatuno_downloads::{Request, Setting};
use tokio::runtime::Handle;
use tokio::sync::{Notify, mpsc, watch};

use crate::application::loading::{self, Job};
use crate::application::shared::{Inner, Ports, Shared, Wanted, locked};
use crate::application::{acting, choosing, joining, resolving};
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
        let (sender, orders) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            book,
            state: watch::Sender::new(State::Loading),
            inner: Mutex::new(Inner::new(sender)),
            changed: Notify::new(),
            wanted,
            turn: tokio::sync::Mutex::new(()),
            choosing: tokio::sync::Mutex::new(()),
        });
        // Held while the tasks start, so none ends the screen before its handle is kept.
        let mut inner = locked(&shared.inner);
        inner.joiner = Some(runtime.spawn(joining::keep(Arc::clone(&shared))));
        inner.resolver = Some(runtime.spawn(resolving::resolve(Arc::clone(&shared), wishes)));
        drop(inner);
        // Not one of the tasks a close ends: it carries out what was asked for before.
        let _orders = runtime.spawn(acting::serve(Arc::clone(&shared), orders));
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

    /// Lists the chapters of `language` alone, or of every language (#1044). The choice is kept
    /// for the book and the user on this device, and the list is fetched again from the start.
    pub fn set_language(&self, language: Option<String>) {
        choosing::choose(&self.shared, &mut locked(&self.shared.inner), language);
        self.shared.changed.notify_one();
    }

    /// Picks every chapter that can be picked of the number of `chapter`, or none of them when
    /// all are picked: the box of the heading of a group. Outside the selection it does nothing.
    pub fn toggle_group(&self, chapter: &ChapterId) {
        acting::toggle_group(&self.shared, chapter);
    }

    /// The Retry command (`BOOK-R3`, `BOOK-G5`): loads the book again after a failure, the page
    /// alone that got no answer, or the chapters from the start after an error of the server or an
    /// offline list; else a book that is the saved copy. Whatever the list says, it
    /// asks again for what the primary action misses. It asks the server also while that is known
    /// to be away.
    pub fn retry(&self) {
        again(&self.shared);
    }

    /// Asks for `asked` for one chapter: the tap of its indicator, as its row says it
    /// ([`Tap::Ask`](crate::domain::Tap::Ask)), or an action of its options. The caller names the
    /// action it showed, so a second tap before the state is drawn asks the same again, which
    /// does nothing, and never the opposite.
    ///
    /// This and the actions below change memory and return: a task carries them out in order, also
    /// when the screen closes meanwhile. What could not be done is told as a
    /// [`Notice`](crate::domain::Notice). A delete asks for no confirmation: the state says
    /// what it takes away, and the caller asks.
    pub fn act_on_chapter(&self, chapter: ChapterId, asked: Request) {
        acting::on_chapter(&self.shared, chapter, asked);
    }

    /// Asks for `asked` for the chapters picked (`DOWN-C4`), and leaves the selection mode. When
    /// it does nothing to any of them, as they are shown, the selection stays.
    pub fn act_on_selection(&self, asked: Request) {
        acting::on_selection(&self.shared, asked);
    }

    /// Asks for `asked` for the whole book: the action of the strip, Delete all, or Download all,
    /// which queues every ready chapter the server lists, loaded or not (`DOWN-C3`), and needs the
    /// server for it. To pause or delete the book stops one that is on its way, whichever screen
    /// asked for it.
    pub fn act_on_book(&self, asked: Request) {
        acting::on_book(&self.shared, asked);
    }

    /// Sets whether the book downloads its new chapters by itself (`DOWN-C14`). The last value
    /// asked for stays. A guest cannot turn it on.
    pub fn set_automatic(&self, setting: Setting) {
        acting::turn(&self.shared, setting);
    }

    /// Starts to pick chapters, with `first` picked: the long press, or the Select button with
    /// none (`DOWN-C4`).
    pub fn start_selection(&self, first: Option<ChapterId>) {
        acting::start_selection(&self.shared, first);
    }

    /// Picks a chapter, or no longer. The mode stays on with none picked; outside it this does
    /// nothing.
    pub fn toggle_selected(&self, chapter: &ChapterId) {
        acting::toggle(&self.shared, chapter);
    }

    /// Whose selection it is: the user of the session of the screen; none for a guest, and until
    /// the screen read its session.
    #[must_use]
    pub fn selection_owner(&self) -> Option<UserId> {
        let inner = locked(&self.shared.inner);
        inner
            .scope
            .as_ref()
            .and_then(|each| each.user_id().cloned())
    }

    /// Starts to pick chapters with `chapters` picked, which the host kept from before its
    /// process ended. It does nothing when `owner`, the user they were picked by, is not the
    /// user of this screen. A chapter not loaded yet is picked when its page arrives.
    pub fn restore_selection(&self, owner: Option<&UserId>, chapters: Vec<ChapterId>) {
        acting::restore_selection(&self.shared, owner, chapters);
    }

    /// Picks every chapter loaded now; one that is loaded later is not picked.
    pub fn select_all(&self) {
        acting::select_all(&self.shared);
    }

    /// Leaves the selection mode.
    pub fn clear_selection(&self) {
        self.shared.select(|_, picked| *picked = None);
    }

    /// The screen has told the notice.
    pub fn dismiss_notice(&self) {
        self.shared.update(|data| data.notice = None);
    }

    /// Closes the object: ends its watches and its loads, and makes every later command do
    /// nothing. The state stays at what it was. The download actions asked for before are the
    /// user's, and are carried out.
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
pub(super) fn restart_list(shared: &Arc<Shared>, inner: &mut Inner, ask: Ask) {
    inner.data.drop_list();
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
