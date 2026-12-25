//! The object of the requests list: a state a subscriber sees at once, three commands, and one
//! task that runs them in order and owns the request in flight.
//!
//! A command only sends an order to the task, so it never waits. The task reads the scope of the
//! session at the start of each load and again when the answer is in: an answer of an older
//! scope is dropped and the list starts over for the user of now.

use std::future::pending;
use std::sync::Arc;

use gatuno_core::{Ask, ErrorCode, RequestScope, UserId};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::application::Ports;
use crate::application::hub::{Order, Orders};
use crate::domain::{
    Failure, ListState, Load, Mark, More, Page, PortFuture, Returns, Source, UserChanges,
    is_whole_list,
};

/// One requests list screen. Dropping it closes it.
#[derive(Debug)]
pub struct ListScreen {
    state: watch::Receiver<ListState>,
    orders: Orders,
    task: JoinHandle<()>,
}

impl ListScreen {
    /// A list that loads at once on `runtime`. It returns with [`Load::Loading`], before any I/O.
    pub(crate) fn open(ports: &Ports, runtime: &Handle) -> Self {
        let (sender, state) = watch::channel(ListState::loading());
        let (orders, inbox) = mpsc::unbounded_channel();
        ports.hub.join(orders.clone());
        // Subscribed before the task reads the scope, so no change between the two is missed.
        let changes = ports.accounts.watch();
        let sources = (inbox, changes, ports.server.returns());
        let task = runtime.spawn(keep(ports.clone(), sender, sources));
        Self {
            state,
            orders,
            task,
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> ListState {
        self.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<ListState> {
        let mut state = self.state.clone();
        // A clone of a receiver nobody waits on has the first values still to see.
        state.mark_unchanged();
        state
    }

    /// The load more command (`REQ-C1`): asks for the next page when there is one and nothing
    /// loads. After a failed page Retry is the way out. After the close it does nothing.
    pub fn load_more(&self) {
        self.order(Order::LoadMore);
    }

    /// The refresh command (`REQ-C2`): loads again from page 1 and keeps what is shown until the
    /// answer. It asks the server also while that is known to be away. A first page in flight is
    /// joined. After the close it does nothing.
    pub fn refresh(&self) {
        self.order(Order::Refresh);
    }

    /// The Retry command: loads again the page that failed, or page 1 when the list shows what
    /// was saved on this device. After the close it does nothing.
    pub fn retry(&self) {
        self.order(Order::Retry);
    }

    fn order(&self, order: Order) {
        // An error means the list is closed.
        self.orders.send(order).unwrap_or(());
    }

    /// Closes the object: drops the request in flight and the watch of the session, and makes
    /// every later command do nothing. The state stays at what it was.
    pub fn close(&self) {
        self.task.abort();
    }
}

impl Drop for ListScreen {
    fn drop(&mut self) {
        self.close();
    }
}

/// A page request in flight, and what it was asked under.
struct Asked {
    scope: RequestScope,
    number: u32,
    since: Mark,
    /// [`List::returns`] when it was asked for.
    returns: u32,
    answer: PortFuture<'static, Result<Page, Failure>>,
}

/// What the task owns.
struct List {
    ports: Ports,
    state: watch::Sender<ListState>,
    /// The scope the list shown belongs to.
    scope: RequestScope,
    /// The next page to ask for.
    next: u32,
    /// Counts how often the server came back.
    returns: u32,
    asked: Option<Asked>,
}

/// What the task woke for.
enum Event {
    Session(Option<UserId>),
    Order(Option<Order>),
    Answer(Result<Page, Failure>),
    /// The server answers again.
    Returned,
}

type Sources = (
    mpsc::UnboundedReceiver<Order>,
    Box<dyn UserChanges>,
    Box<dyn Returns>,
);

async fn keep(ports: Ports, state: watch::Sender<ListState>, mut sources: Sources) {
    let mut list = List {
        scope: ports.accounts.scope(),
        ports,
        state,
        next: 1,
        returns: 0,
        asked: None,
    };
    start_over(&mut list);
    while let Some(event) = next_event(&mut list, &mut sources).await {
        handle(&mut list, event);
    }
}

/// The next event; `None` when no command can come any more.
async fn next_event(list: &mut List, (inbox, changes, returns): &mut Sources) -> Option<Event> {
    let event = tokio::select! {
        biased;
        user = changes.next() => Event::Session(user),
        order = inbox.recv() => Event::Order(order),
        () = returns.next() => Event::Returned,
        answer = answer_of(&mut list.asked) => Event::Answer(answer),
    };
    (!matches!(event, Event::Order(None))).then_some(event)
}

async fn answer_of(asked: &mut Option<Asked>) -> Result<Page, Failure> {
    match asked {
        Some(asked) => (&mut asked.answer).await,
        None => pending().await,
    }
}

fn handle(list: &mut List, event: Event) {
    match event {
        Event::Session(user) => follow_session(list, user.as_ref()),
        Event::Order(Some(order)) => obey(list, order),
        Event::Order(None) => {}
        Event::Answer(answer) => settle(list, answer),
        Event::Returned => returned(list),
    }
}

fn obey(list: &mut List, order: Order) {
    let load = list.state.borrow().load;
    match (order, load) {
        (Order::Created(scope, request), _) if scope == list.scope => {
            list.state.send_modify(|state| state.insert(request));
            reload_failed(list, load);
        }
        (Order::LoadMore, Load::Ready(More::Available)) | (Order::Retry, Load::MoreFailed(_)) => {
            ask_next(list);
        }
        (Order::Retry, Load::Failed(_) | Load::Ready(More::Unknown)) | (Order::Reload, _) => {
            refresh(list, Ask::Server);
        }
        (Order::Refresh, load) if !matches!(load, Load::Loading | Load::Refreshing) => {
            refresh(list, Ask::Server);
        }
        _ => {}
    }
}

/// A creation worked, so the server answers again: a list that failed loads with it.
fn reload_failed(list: &mut List, load: Load) {
    if matches!(load, Load::Failed(_)) {
        refresh(list, Ask::Server);
    }
}

/// The server answers again: what came without it is asked for once more. A request in flight is
/// judged when it ends.
fn returned(list: &mut List) {
    list.returns = list.returns.saturating_add(1);
    if list.asked.is_none() {
        repeat(list);
    }
}

fn repeat(list: &mut List) {
    let (load, source) = {
        let state = list.state.borrow();
        (state.load, state.source)
    };
    match load {
        Load::MoreFailed(failure) if is_silence(failure) => ask_next(list),
        Load::Failed(failure) if is_silence(failure) => refresh(list, Ask::Saved),
        Load::Ready(_) if source == Some(Source::Saved) => refresh(list, Ask::Saved),
        _ => {}
    }
}

/// Whether the server gave no answer. An error of it is left to Retry.
const fn is_silence(failure: Failure) -> bool {
    matches!(
        failure,
        Failure::Offline | Failure::Code(ErrorCode::Transient)
    )
}

/// Publishes the answer of the page in flight, unless the session it was asked under is over.
fn settle(list: &mut List, answer: Result<Page, Failure>) {
    let Some(asked) = list.asked.take() else {
        return;
    };
    let now = list.ports.accounts.scope();
    if !asked.scope.is_current(&now) {
        list.scope = now;
        start_over(list);
        return;
    }
    match answer {
        Ok(page) => accept(list, &asked, page),
        Err(failure) => reject(list, asked.number, failure),
    }
    if asked.returns != list.returns {
        repeat(list);
    }
}

/// Shows nothing and loads page 1 for the user of the scope. A guest has no requests to ask for:
/// the destination is for signed-in users (`REQ-G3`).
fn start_over(list: &mut List) {
    list.asked = None;
    list.state.send_replace(ListState::loading());
    if list.scope.user_id().is_some() {
        ask(list, (1, Ask::Saved));
    } else {
        reject(list, 1, Failure::Code(ErrorCode::Unauthorized));
    }
}

/// The user may have changed. The same user with new roles is the same scope.
fn follow_session(list: &mut List, user: Option<&UserId>) {
    // Reading the scope can wait for the secret store: what another user sees goes first.
    let blanked = user != list.scope.user_id();
    if blanked {
        list.asked = None;
        list.state.send_replace(ListState::loading());
    }
    let now = list.ports.accounts.scope();
    // The user may be back already: the list was emptied all the same.
    if blanked || now != list.scope {
        list.scope = now;
        start_over(list);
    }
}

/// Loads page 1 again and keeps what is shown until the answer.
fn refresh(list: &mut List, wanted: Ask) {
    if list.scope.user_id().is_some() {
        list.state.send_modify(ListState::refreshing);
        ask(list, (1, wanted));
    }
}

fn ask_next(list: &mut List) {
    list.state
        .send_modify(|state| state.load = Load::LoadingMore);
    ask(list, (list.next, Ask::Saved));
}

/// Asks for a page, dropping the request in flight.
fn ask(list: &mut List, (number, wanted): (u32, Ask)) {
    let since = list.ports.hub.journal.mark();
    let (requests, scope) = (Arc::clone(&list.ports.requests), list.scope.clone());
    list.asked = Some(Asked {
        scope: scope.clone(),
        number,
        since,
        returns: list.returns,
        answer: Box::pin(async move { requests.page(&scope, (number, since, wanted)).await }),
    });
}

fn accept(list: &mut List, asked: &Asked, mut page: Page) {
    list.next = asked.number.saturating_add(1);
    if asked.number > 1 && !is_whole_list(page.listed) {
        list.state.send_modify(|state| state.append(&page));
        return;
    }
    let found = std::mem::take(&mut page.requests);
    let journal = &list.ports.hub.journal;
    let all = journal.complete((&asked.scope, asked.since), found);
    list.state.send_modify(|state| state.replace(&page, all));
}

fn reject(list: &List, number: u32, failure: Failure) {
    let load = if number > 1 {
        Load::MoreFailed(failure)
    } else {
        Load::Failed(failure)
    };
    list.state.send_modify(|state| state.load = load);
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
