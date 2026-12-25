//! The port over `http`: the two requests, and their answers handed to the [`Desk`].

use std::sync::{Arc, OnceLock};

use gatuno_core::{ErrorCode, RequestScope};
use gatuno_http::{Http, Response, endpoint};

use crate::adapters::desk::{Answer, Desk, Stamp};
use crate::adapters::limits::{bounded, origin_of};
use crate::adapters::wire::{accepted, answer_in, body_of, created_in, failure_of};
use crate::domain::{Account, Attempt, Entered, Entrance, Failure, Landing, Notice, PortFuture};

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

    fn take_notice(&self) -> Option<Notice> {
        self.desk.take_notice()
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

    /// Posts the account.
    async fn post(&self, route: &str, account: &Account) -> Result<Response, Failure> {
        let request = self.http.post(route).body(body_of(account)?);
        bounded(request).send().await.map_err(failure_of)
    }

    async fn register(&self, account: &Account) -> Result<(), Failure> {
        self.stamp();
        let response = self.post(endpoint::SIGN_UP, account).await?;
        let response = accepted(response, Failure::Unexpected)?;
        created_in(response.body(), origin_of(&self.http)?)
    }

    async fn ask(&self, account: &Account) -> Result<Answer, Failure> {
        let response = self.post(endpoint::SIGN_IN, account).await?;
        let response = accepted(response, Failure::InvalidCredentials)?;
        answer_in(response.body(), origin_of(&self.http)?)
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
