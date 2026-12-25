//! What the list does when the session changes twice at once, over scripted ports: the real
//! session gives no way to hold it between the two.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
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
struct OneRequest(AtomicUsize);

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
    let waiting = tokio::time::timeout(Duration::from_secs(10), state.wait_for(done));
    waiting.await.is_ok_and(|found| found.is_ok())
}

#[test]
fn a_list_emptied_for_a_user_who_is_gone_again_loads_again() {
    let (flicker, requests) = (Flicker::default(), Arc::new(OneRequest::default()));
    let ports = Ports {
        requests: Arc::<OneRequest>::clone(&requests),
        accounts: Arc::new(flicker.clone()),
        server: Arc::new(Steady),
        hub: Arc::new(Hub::new(Arc::default())),
    };
    let runtime = Builder::new_current_thread().enable_time().build().unwrap();
    let seen = runtime.block_on(async {
        let list = ListScreen::open(&ports, &Handle::current());
        let first = shown(&list, (&requests, 1)).await;
        flicker.0.notify_one();
        (first, shown(&list, (&requests, 2)).await)
    });
    assert_eq!(seen, (true, true));
}
