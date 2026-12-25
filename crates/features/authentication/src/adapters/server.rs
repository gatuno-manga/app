//! The port over `http`: the two requests, and their answers handed to the [`Desk`].

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gatuno_core::{ErrorCode, RequestScope, ServerAddress, ServerOrigin};
use gatuno_http::{Http, Response, endpoint};

use crate::adapters::desk::{Answer, Desk, Stamp};
use crate::adapters::wire::{accepted, answer_in, body_of, created_in, failure_of};
use crate::domain::{Account, Attempt, Entered, Entrance, Failure, Landing, PortFuture};

/// How long sending a request may take, the connection included; the client gives a connection
/// that does not open the same time.
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a request waits for its answer. A small server can take many seconds to hash a
/// password, and giving up on a sign-up leaves the user not knowing whether the account exists.
const RECEIVE_TIMEOUT: Duration = Duration::from_secs(20);
/// The most one request may take, so a server that sends its answer in drops cannot keep the
/// form busy. A sign-up sends two requests, one after the other, so it takes twice this at most.
const DEADLINE: Duration = Duration::from_secs(30);
/// More than any answer of the two routes.
const MAX_ANSWER: u64 = 65_536;

/// The entrance over the server of `http`.
#[derive(Debug, Clone)]
pub struct ServerEntrance {
    http: Arc<Http>,
    desk: Arc<Desk>,
}

impl ServerEntrance {
    /// The entrance over `http` whose answers land on `desk`.
    #[must_use]
    pub const fn new(http: Arc<Http>, desk: Arc<Desk>) -> Self {
        Self { http, desk }
    }
}

impl Entrance for ServerEntrance {
    fn begin(&self) -> Arc<dyn Attempt> {
        Arc::new(ServerAttempt {
            http: Arc::clone(&self.http),
            desk: Arc::clone(&self.desk),
            number: self.desk.begin(),
            scope: OnceLock::new(),
        })
    }
}

/// One submit. The session is read when its first request starts, not when it is made: that
/// read can wait for the secret store, and a submit is made on the main thread.
#[derive(Debug)]
struct ServerAttempt {
    http: Arc<Http>,
    desk: Arc<Desk>,
    number: u64,
    scope: OnceLock<RequestScope>,
}

impl ServerAttempt {
    fn stamp(&self) -> Stamp {
        Stamp {
            number: self.number,
            scope: self.scope.get_or_init(|| self.desk.scope()).clone(),
        }
    }

    /// Posts the account. It stays on the origin of the server: a redirect must not carry a
    /// password to another host.
    async fn post(&self, route: &str, account: &Account) -> Result<Response, Failure> {
        let request = self
            .http
            .post(route)
            .header("content-type", "application/json")
            .body(body_of(account)?)
            .same_origin_only()
            .max_body(MAX_ANSWER)
            .timeouts(SEND_TIMEOUT, RECEIVE_TIMEOUT)
            .deadline(DEADLINE)
            .any_status();
        request.send().await.map_err(failure_of)
    }

    async fn register(&self, account: &Account) -> Result<(), Failure> {
        self.stamp();
        let response = self.post(endpoint::SIGN_UP, account).await?;
        let response = accepted(response, Failure::Unexpected)?;
        created_in(response.body(), self.origin()?)
    }

    async fn ask(&self, account: &Account) -> Result<Answer, Failure> {
        let response = self.post(endpoint::SIGN_IN, account).await?;
        let response = accepted(response, Failure::InvalidCredentials)?;
        answer_in(response.body(), self.origin()?)
    }

    fn origin(&self) -> Result<&ServerOrigin, Failure> {
        self.http
            .base_url()
            .map(ServerAddress::origin)
            .ok_or(Failure::Failed(ErrorCode::NoServer))
    }

    async fn arrive(&self, account: &Account) -> Box<dyn Landing> {
        let stamp = self.stamp();
        let answer = self.ask(account).await;
        Box::new(Arrived {
            desk: Arc::clone(&self.desk),
            stamp,
            answer,
        })
    }
}

impl Attempt for ServerAttempt {
    fn create<'port>(
        &'port self,
        account: &'port Account,
    ) -> PortFuture<'port, Result<(), Failure>> {
        Box::pin(self.register(account))
    }

    fn enter<'port>(&'port self, account: &'port Account) -> PortFuture<'port, Box<dyn Landing>> {
        Box::pin(self.arrive(account))
    }
}

/// An answer on its way to the desk.
#[derive(Debug)]
struct Arrived {
    desk: Arc<Desk>,
    stamp: Stamp,
    answer: Result<Answer, Failure>,
}

impl Landing for Arrived {
    fn land(self: Box<Self>) -> PortFuture<'static, Result<Entered, Failure>> {
        Box::pin(land(*self))
    }
}

/// The secret store answers synchronously, so the landing runs where it may block.
async fn land(arrived: Arrived) -> Result<Entered, Failure> {
    let landing =
        tokio::task::spawn_blocking(move || arrived.desk.land(&arrived.stamp, arrived.answer));
    landing
        .await
        .unwrap_or(Err(Failure::Failed(ErrorCode::Transient)))
}
