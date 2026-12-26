//! What the list does when the session changes twice at once, and when it closes while its task
//! runs, over scripted ports: the real ones give no way to hold it there.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gatuno_core::{Ask, Generation, RequestScope, UserId};
use tokio::runtime::{Builder, Handle};
use tokio::sync::Notify;

use crate::application::{Hub, ListScreen, Ports};
use crate::domain::{
    Accounts, BookRequest, Draft, Failure, ListState, Mark, Page, PortFuture, RequestId, Requests,
    Returns, Server, Source, SubmitError, UserChanges,
};

fn user(first: char) -> UserId {
    UserId::new(&format!("{first}23e4567-e89b-12d3-a456-426614174000")).unwrap()
}

fn request() -> BookRequest {
    let draft = Draft {
        title: "Akira".to_owned(),
        url: "https://books.example".to_owned(),
        reason: None,
    };
    BookRequest::created(RequestId::new("1").unwrap(), draft)
}

/// A session that said "another user" and is back at the first by the time it is asked.
#[derive(Debug, Clone, Default)]
struct Flicker(Arc<Notify>);

impl Accounts for Flicker {
    fn scope(&self) -> RequestScope {
        RequestScope::new(Generation::new(1), self.user())
    }

    fn user(&self) -> Option<UserId> {
        Some(user('1'))
    }

    fn watch(&self) -> Box<dyn UserChanges> {
        Box::new(self.clone())
    }
}

async fn another(flicker: &Notify) -> Option<UserId> {
    flicker.notified().await;
    Some(user('2'))
}

impl UserChanges for Flicker {
    fn next(&mut self) -> PortFuture<'_, Option<UserId>> {
        Box::pin(another(&self.0))
    }
}

/// A server that never goes away.
#[derive(Debug)]
struct Steady;

impl Server for Steady {
    fn returns(&self) -> Box<dyn Returns> {
        Box::new(Self)
    }
}

impl Returns for Steady {
    fn next(&mut self) -> PortFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
}

/// Answers one request, and counts how often it is asked.
#[derive(Debug, Default)]
struct OneRequest(AtomicUsize, Mutex<Option<Brake>>);

/// Stops the task of the list in the middle of a step, where an abort does not reach it.
#[derive(Debug)]
struct Brake {
    arrived: Sender<()>,
    freed: Receiver<()>,
}

impl Brake {
    fn stop(self) {
        self.arrived.send(()).unwrap();
        self.freed.recv_timeout(LIMIT).unwrap();
    }
}

/// Only reached when the code under test is broken.
const LIMIT: Duration = Duration::from_secs(10);

fn page() -> Page {
    Page {
        requests: vec![request()],
        listed: 1,
        source: Source::Server,
    }
}

impl Requests for OneRequest {
    fn page<'port>(
        &'port self,
        _: &'port RequestScope,
        _: (u32, Mark, Ask),
    ) -> PortFuture<'port, Result<Page, Failure>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let brake = self.1.lock().unwrap().take();
        brake.map(Brake::stop).unwrap_or_default();
        Box::pin(std::future::ready(Ok(page())))
    }

    fn create(&self, _: Draft) -> PortFuture<'_, Result<BookRequest, SubmitError>> {
        Box::pin(std::future::ready(Err(SubmitError::Offline)))
    }

    fn save(&self, _: &RequestScope, _: &BookRequest) {}

    fn forget_departed(&self) {}
}

/// Waits until the list was asked for `asked` times and shows its request.
async fn shown(list: &ListScreen, (requests, asked): (&OneRequest, usize)) -> bool {
    let done =
        |state: &ListState| requests.0.load(Ordering::SeqCst) == asked && state.requests.len() == 1;
    let mut state = list.watch();
    let waiting = tokio::time::timeout(LIMIT, state.wait_for(done));
    waiting.await.is_ok_and(|found| found.is_ok())
}

fn ports(flicker: &Flicker, requests: &Arc<OneRequest>) -> Ports {
    Ports {
        requests: Arc::<OneRequest>::clone(requests),
        accounts: Arc::new(flicker.clone()),
        server: Arc::new(Steady),
        hub: Arc::new(Hub::new(Arc::default())),
    }
}

/// The task takes the answer and the command it was told since before the abort ends it.
#[test]
fn a_list_closed_in_the_middle_of_a_step_takes_no_later_command() {
    let ((arrived, stopped), (free, freed)) = (channel(), channel());
    let brake = Mutex::new(Some(Brake { arrived, freed }));
    let requests = Arc::new(OneRequest(AtomicUsize::new(0), brake));
    let ports = ports(&Flicker::default(), &requests);
    let runtime = Builder::new_multi_thread().enable_time().build().unwrap();
    let list = ListScreen::open(&ports, runtime.handle());
    stopped.recv_timeout(LIMIT).unwrap();
    list.close();
    list.refresh();
    free.send(()).unwrap();
    let ended = runtime.block_on(async { tokio::time::timeout(LIMIT, list.orders.closed()).await });
    assert!(ended.is_ok(), "the task ends");
    assert_eq!(requests.0.load(Ordering::SeqCst), 1, "nothing is asked for");
    assert_eq!(list.state(), ListState::loading(), "the state stays");
}

#[test]
fn a_list_emptied_for_a_user_who_is_gone_again_loads_again() {
    let (flicker, requests) = (Flicker::default(), Arc::new(OneRequest::default()));
    let ports = ports(&flicker, &requests);
    let runtime = Builder::new_current_thread().enable_time().build().unwrap();
    let seen = runtime.block_on(async {
        let list = ListScreen::open(&ports, &Handle::current());
        let first = shown(&list, (&requests, 1)).await;
        flicker.0.notify_one();
        (first, shown(&list, (&requests, 2)).await)
    });
    assert_eq!(seen, (true, true));
}
