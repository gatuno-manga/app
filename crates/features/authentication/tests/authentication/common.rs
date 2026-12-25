//! The authentication object over real parts, and the fixtures its tests share.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use gatuno_authentication::domain::{SignInInput, SignInOutcome, SignUpInput, SignUpOutcome};
use gatuno_authentication::{Authentication, Challenge, SignIn, SignUp, Wiring};
use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_http::{Config, Http, Reachability, Reply, SentRequest, WireResponse, endpoint};
use gatuno_session::{AuthState, Owner, SecretStore, Session, TestAuth, Token};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, block_on_paused};
use http::{HeaderMap, StatusCode};
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};

/// A first user.
pub const ADA: &str = "aaaaaaaa-0000-4000-8000-000000000001";
/// A second user.
pub const BOB: &str = "bbbbbbbb-0000-4000-8000-000000000002";
/// The email the forms send.
pub const EMAIL: &str = "ada@example.com";
/// A password every rule takes.
pub const PASSWORD: &str = "MyP@ssw0rd";
/// The server of the scripted client.
const SERVER: &str = "https://gatuno.example";
/// More than any test takes.
const LIMIT: Duration = Duration::from_secs(20);

/// Runs a scenario on a runtime with real time and sockets.
pub fn run<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

/// Runs a scenario over the scripted client, with the clock paused.
pub fn run_paused<F: Future>(scenario: F) -> F::Output {
    block_on_paused(scenario).expect("runtime")
}

/// A token with `payload`, as the api signs one.
pub fn jwt(payload: &Value) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let header = part(&json!({"alg": "HS256", "typ": "JWT"}));
    format!("{header}.{}.c2ln", part(payload))
}

/// What the api answers a mobile client that signed in as `user`.
pub fn tokens(user: &str) -> Value {
    let access = json!({
        "iss": "login", "sub": user, "email": EMAIL, "roles": ["user"],
        "sessionId": "0199", "iat": 1_760_000_000, "exp": 4_000_000_000_u32, "aud": "gatuno",
    });
    json!({
        "accessToken": jwt(&access),
        "refreshToken": jwt(&json!({"sub": user, "jti": "0198", "familyId": "0197"})),
        "sessionId": "0199",
    })
}

/// A challenge token named by `label`, that lasts 5 minutes.
pub fn challenge_token(label: &str) -> String {
    let times = json!({
        "sub": ADA, "email": EMAIL, "purpose": "mfa-login", "authMethod": "password",
        "riskLevel": "high", "label": label, "iat": 1_760_000_000, "exp": 1_760_000_300,
    });
    jwt(&times)
}

/// What the api answers when it asks for a second factor.
pub fn mfa(token: &str) -> Value {
    json!({"mfaRequired": true, "mfaType": "totp", "mfaToken": token})
}

/// The pending challenge that holds `token`.
pub fn pending(token: &str) -> Challenge {
    Challenge::Pending(Token::new(token))
}

/// The sign-in form filled in well.
pub fn sign_in_input() -> SignInInput {
    SignInInput {
        email: EMAIL.to_owned(),
        password: PASSWORD.to_owned(),
    }
}

/// The sign-up form filled in well.
pub fn sign_up_input() -> SignUpInput {
    SignUpInput {
        email: EMAIL.to_owned(),
        password: PASSWORD.to_owned(),
        confirmation: PASSWORD.to_owned(),
    }
}

/// The authentication object and the parts under it.
#[derive(Debug)]
pub struct Rig {
    /// The object under test.
    pub auth: Authentication,
    /// The session it signs in to.
    pub session: Arc<Session>,
    /// The secret store under the session.
    pub secrets: Arc<FakeSecretStore>,
}

fn signed_out(store: Arc<dyn SecretStore>, server: &ServerOrigin) -> Arc<Session> {
    let session = Session::with_auth_state(store, server.clone(), &TestAuth::SignedOut);
    Arc::new(session.expect("session"))
}

/// The authentication object over `session` and `http`.
pub fn built(session: &Arc<Session>, http: Http) -> Authentication {
    Authentication::build(Wiring {
        session: Arc::clone(session),
        http: Arc::new(http),
        runtime: Handle::current(),
    })
}

impl Rig {
    fn over(server: &ServerAddress, client: impl FnOnce(Config) -> Http) -> Self {
        let secrets = Arc::new(FakeSecretStore::new());
        let session = signed_out(Arc::<FakeSecretStore>::clone(&secrets), server.origin());
        let config = Config::new(Arc::clone(&session), Some(server.clone()), "device-1");
        Self {
            auth: built(&session, client(config)),
            session,
            secrets,
        }
    }

    /// Over the reqwest client and a mock server.
    pub fn at(api: &HttpMock) -> Self {
        let server = ServerAddress::new(&api.uri()).expect("address");
        Self::over(&server, |config| Http::build(config).expect("client"))
    }

    /// Who is signed in.
    pub fn user(&self) -> Option<String> {
        let state = self.session.auth_state().current();
        state.user_id().map(|user| user.as_str().to_owned())
    }

    /// How many entries of the session are saved.
    pub fn saved(&self) -> usize {
        self.secrets.entry_count(Owner::Session)
    }

    /// Nobody is signed in and nothing is saved.
    pub fn assert_untouched(&self) {
        assert_eq!(self.session.auth_state().current(), AuthState::SignedOut);
        assert_eq!(self.saved(), 0);
    }

    /// Signs in on a new screen and answers how it ended.
    pub async fn sign_in(&self) -> SignInOutcome {
        let screen = self.auth.open_sign_in();
        screen.submit(sign_in_input());
        sign_in_end(&screen).await
    }
}

/// How the running submit of `screen` ends.
pub async fn sign_in_end(screen: &SignIn) -> SignInOutcome {
    let mut state = screen.watch();
    let ended = tokio::time::timeout(LIMIT, state.wait_for(|state| state.outcome.is_some()));
    let state = *ended.await.expect("in time").expect("open");
    state.outcome.expect("outcome")
}

/// How the running submit of `screen` ends.
pub async fn sign_up_end(screen: &SignUp) -> SignUpOutcome {
    let mut state = screen.watch();
    let ended = tokio::time::timeout(LIMIT, state.wait_for(|state| state.outcome.is_some()));
    let state = *ended.await.expect("in time").expect("open");
    state.outcome.expect("outcome")
}

/// Mounts an answer for the `POST` of `route`.
pub async fn mount(api: &HttpMock, route: &str, answer: ResponseTemplate) {
    let mock = Mock::given(method("POST")).and(path(route));
    mock.respond_with(answer).mount(api.server()).await;
}

/// A server whose sign-in gives `answer`.
pub async fn signing_in(answer: ResponseTemplate) -> HttpMock {
    let api = HttpMock::start().await;
    mount(&api, endpoint::SIGN_IN, answer).await;
    api
}

/// The 201 Nest gives a `POST`, with `body`.
pub fn created(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_json(body)
}

/// The error body of the api.
pub fn refusal(status: u16, message: &str) -> ResponseTemplate {
    let body = json!({"statusCode": status, "message": message, "error": "x"});
    ResponseTemplate::new(status).set_body_json(body)
}

/// A request the scripted server got and has not answered.
#[derive(Debug)]
pub struct Asked {
    /// The request.
    pub request: SentRequest,
    answer: oneshot::Sender<Reply>,
}

impl Asked {
    /// Answers with `status` and `body`. The client may be gone.
    pub fn reply(self, status: u16, body: &Value) {
        let wire = WireResponse {
            status: StatusCode::from_u16(status).expect("status"),
            headers: HeaderMap::new(),
            body: Bytes::from(body.to_string()),
        };
        self.answer.send(Ok(wire)).ok();
    }

    /// Fails the request.
    pub fn fail(self, failure: gatuno_http::TransportFailure) {
        self.answer.send(Err(failure)).ok();
    }
}

/// The server of a scripted client: the test answers each request when it wants.
#[derive(Debug)]
pub struct Script {
    asked: mpsc::UnboundedReceiver<Asked>,
}

async fn answered(answer: oneshot::Receiver<Reply>) -> Reply {
    answer
        .await
        .unwrap_or(Err(gatuno_http::TransportFailure::Transient))
}

/// The answer to a health probe, which the client sends after a timeout: the server is there,
/// only slow.
fn healthy() -> WireResponse {
    WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::new(),
        body: Bytes::new(),
    }
}

/// Hands `request` to the test, except a health probe.
fn ask(test: &mpsc::UnboundedSender<Asked>, request: SentRequest) -> oneshot::Receiver<Reply> {
    let (answer, reply) = oneshot::channel();
    if request.url.path() == endpoint::HEALTH_LIVENESS {
        answer.send(Ok(healthy())).ok();
    } else {
        test.send(Asked { request, answer }).ok();
    }
    reply
}

/// A client whose requests wait for the test. Its health probes are answered at once.
pub fn scripted_client(config: Config) -> (Http, Script) {
    let (sender, asked) = mpsc::unbounded_channel();
    let http = Http::with_reachability(config, Reachability::Reachable, move |request| {
        Box::pin(answered(ask(&sender, request)))
    });
    (http, Script { asked })
}

impl Script {
    /// The next request.
    pub async fn next(&mut self) -> Asked {
        let next = tokio::time::timeout(LIMIT, self.asked.recv());
        next.await.expect("in time").expect("a request")
    }

    /// No request waits.
    pub fn assert_quiet(&mut self) {
        assert!(self.asked.try_recv().is_err());
    }
}

/// The address of the scripted server.
pub fn scripted_server() -> ServerAddress {
    ServerAddress::new(SERVER).expect("address")
}

/// A rig over a scripted server.
pub fn scripted() -> (Rig, Script) {
    let mut script = None;
    let rig = Rig::over(&scripted_server(), |config| {
        let (http, answers) = scripted_client(config);
        script = Some(answers);
        http
    });
    (rig, script.expect("script"))
}

/// Lets the tasks run until all of them wait.
pub async fn settle() {
    tokio::time::sleep(Duration::from_secs(1)).await;
}
