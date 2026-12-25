//! The port of the MFA settings page over `http` and `session`.

use std::sync::Arc;

use bytes::Bytes;
use gatuno_core::{RequestScope, UserId};
use gatuno_http::{Http, RequestBuilder, Response, endpoint};
use gatuno_session::{AuthState, Session, Watch};

use crate::adapters::factor_wire::{code_body, codes_in, disabled_in, setup_in, status_in};
use crate::adapters::limits::bounded;
use crate::adapters::wire::failure_of;
use crate::domain::{
    BackupCodes, Changes, Code, Failure, MfaFailure, PortFuture, SetupKey, TotpStatus, Visit,
    Visitors,
};

const SUPERSEDED: MfaFailure = MfaFailure::Other(Failure::Superseded);

/// Who is signed in to `session`, with their settings on the server of `http`.
#[derive(Debug, Clone)]
pub struct SessionVisitors {
    session: Arc<Session>,
    http: Arc<Http>,
}

impl SessionVisitors {
    /// The port over `session` and `http`.
    #[must_use]
    pub const fn new(session: Arc<Session>, http: Arc<Http>) -> Self {
        Self { session, http }
    }
}

impl Visitors for SessionVisitors {
    fn user(&self) -> Option<UserId> {
        self.session.auth_state().current().user_id().cloned()
    }

    fn changes(&self) -> Box<dyn Changes> {
        Box::new(AuthChanges(self.session.auth_state()))
    }

    fn visit(&self) -> Option<Arc<dyn Visit>> {
        let scope = self.session.scope();
        let user = scope.user_id().cloned()?;
        Some(Arc::new(ServerVisit {
            parts: self.clone(),
            scope,
            user,
        }))
    }
}

#[derive(Debug)]
struct AuthChanges(Watch<AuthState>);

impl AuthChanges {
    async fn wait(&mut self) -> bool {
        self.0.changed().await.is_some()
    }
}

impl Changes for AuthChanges {
    fn next(&mut self) -> PortFuture<'_, bool> {
        Box::pin(self.wait())
    }
}

/// The settings of `user`, for as long as the session is `scope`.
#[derive(Debug)]
struct ServerVisit {
    parts: SessionVisitors,
    scope: RequestScope,
    user: UserId,
}

impl ServerVisit {
    fn ensure_current(&self) -> Result<(), MfaFailure> {
        self.is_current().then_some(()).ok_or(SUPERSEDED)
    }

    /// Sends `request` for this user only: a set-up started for the next one would turn their
    /// second factor off. The client reads the session again when the request starts, right after
    /// the check here, and drops an answer that crosses a change.
    async fn send(&self, request: RequestBuilder<'_>) -> Result<Response, MfaFailure> {
        let request = bounded(request);
        self.ensure_current()?;
        let sent = request.send().await;
        self.ensure_current()?;
        sent.map_err(failure_of).map_err(MfaFailure::Other)
    }

    async fn post(&self, route: &str, body: Bytes) -> Result<Response, MfaFailure> {
        self.send(self.parts.http.post(route).body(body)).await
    }

    async fn read_status(&self) -> Result<TotpStatus, MfaFailure> {
        let request = self.parts.http.get(endpoint::MFA_STATUS);
        status_in(self.send(request).await?)
    }

    async fn start_setup(&self) -> Result<SetupKey, MfaFailure> {
        let request = self.parts.http.post(endpoint::MFA_TOTP_SETUP);
        setup_in(self.send(request).await?)
    }

    async fn verify_setup(&self, code: &Code) -> Result<BackupCodes, MfaFailure> {
        let body = code_body(code).map_err(MfaFailure::Other)?;
        codes_in(self.post(endpoint::MFA_TOTP_VERIFY_SETUP, body).await?)
    }

    async fn turn_off(&self, code: &Code) -> Result<(), MfaFailure> {
        let body = code_body(code).map_err(MfaFailure::Other)?;
        disabled_in(self.post(endpoint::MFA_TOTP_DISABLE, body).await?)
    }
}

impl Visit for ServerVisit {
    fn user(&self) -> &UserId {
        &self.user
    }

    fn is_current(&self) -> bool {
        self.scope.is_current(&self.parts.session.scope())
    }

    fn status(&self) -> PortFuture<'_, Result<TotpStatus, MfaFailure>> {
        Box::pin(self.read_status())
    }

    fn begin(&self) -> PortFuture<'_, Result<SetupKey, MfaFailure>> {
        Box::pin(self.start_setup())
    }

    fn confirm<'port>(
        &'port self,
        code: &'port Code,
    ) -> PortFuture<'port, Result<BackupCodes, MfaFailure>> {
        Box::pin(self.verify_setup(code))
    }

    fn disable<'port>(&'port self, code: &'port Code) -> PortFuture<'port, Result<(), MfaFailure>> {
        Box::pin(self.turn_off(code))
    }
}
