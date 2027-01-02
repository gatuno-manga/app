//! The object of the downloads page.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_downloads::Request;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};

use crate::application::shared::{Ports, Shared};
use crate::application::{acting, joining};
use crate::domain::{Arrangement, Sort, State};

/// One downloads page. Dropping it closes it. Every call returns at once and touches memory only.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
}

impl Screen {
    /// The page sorted by `sort`, read at once on `runtime`. It follows the user of the session: a
    /// guest has downloads too, and after a change of user it shows those of the new one.
    #[must_use]
    pub fn open(ports: Ports, runtime: &Handle, sort: Sort) -> Self {
        let (sender, orders) = mpsc::unbounded_channel();
        // Made before the first read, so no change between the two is missed.
        let wake = ports.changes.watch();
        let shared = Arc::new(Shared::new(ports, Arrangement::by(sort), sender));
        let joiner = runtime.spawn(joining::keep(Arc::clone(&shared), wake));
        shared.inner().joiner = Some(joiner);
        // Not ended by a close: it carries out what was asked for before.
        let _orders = runtime.spawn(acting::serve(Arc::clone(&shared), orders));
        Self { shared }
    }

    /// The state now. Right after a change of user it has nothing of the one before.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.settle();
        self.shared.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.settle();
        self.shared.state.subscribe()
    }

    /// Sorts the rows by `sort`, those on the page too.
    pub fn set_sort(&self, sort: Sort) {
        self.shared
            .update(|inner| inner.arrangement = Arrangement::by(sort));
    }

    /// Sorts the rows again by what they are sorted by: the user came back to the page. While they
    /// look at it the rows keep their places ([`Arrangement`]). It also reads the free space again,
    /// which nothing tells of.
    pub fn arrange(&self) {
        self.shared
            .update(|inner| inner.arrangement = Arrangement::by(inner.arrangement.sort()));
    }

    /// Reads the records again after they could not be.
    pub fn retry(&self) {
        self.shared.update(|_| ());
    }

    /// Asks for `asked` for the downloads of a book: pause, resume, try again or delete. The
    /// caller names the action it showed; a chapter it does not fit is left as it is, so a second tap
    /// does nothing more. A delete asks for no confirmation: the state says what it takes away, and
    /// the caller asks. [`Request::Download`] does nothing here.
    pub fn act_on_book(&self, book: BookId, asked: Request) {
        acting::act(&self.shared, asked, Some(book));
    }

    /// [`Screen::act_on_book`] for every book of the user.
    pub fn act_on_all(&self, asked: Request) {
        acting::act(&self.shared, asked, None);
    }

    /// The page has told the notice.
    pub fn dismiss_notice(&self) {
        self.shared.update(|inner| inner.notice = None);
    }

    /// Closes the page: ends its watch and its reads, and makes every later command do nothing.
    /// The actions asked for before are the user's, and are carried out.
    pub fn close(&self) {
        self.shared.inner().stop();
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}
