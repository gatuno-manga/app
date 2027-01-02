//! The client: the origin rule, the redirect loop, the generation rule and the error mapping.

use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

use bytes::Bytes;
use gatuno_core::{RequestScope, ServerAddress, ServerOrigin, ServerPresence};
use gatuno_session::{RefreshPort, Session, Token};
use http::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, LOCATION, REFERER};
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use tokio::task::AbortHandle;
use tokio::time::sleep_until;
use url::Url;

use crate::constants::{
    CLIENT_PLATFORM, CLIENT_PLATFORM_HEADER, DEVICE_ID_HEADER, MAX_REDIRECTS,
    REFERER as REFERER_VALUE, endpoint,
};
use crate::error::{BaseUrlAlreadySet, BuildError, HttpError};
use crate::reachability::{Health, Link, Monitor, Reachability, drive};
use crate::refresh::{HttpRefresh, carries_bearer, is_unauthenticated, renew, retries_after_401};
use crate::request::{
    Accepts, Credentials, Downgrade, Effect, Reach, Refusal, RequestBuilder, Spec, Target,
};
use crate::response::{Download, Response};
use crate::throttle::{Patience, Turn, Turns, is_throttled, server_time, wait_named};
use crate::transport::{
    Limits, Opened, Reply, SentRequest, Transport, TransportFailure, WireResponse,
};
use crate::watch::Watch;

/// What the client is built from, all values: `Core` (#380) reads the bootstrap file and the
/// device id and passes them in. This crate reads no file.
#[derive(Debug, Clone)]
pub struct Config {
    session: Arc<Session>,
    base_url: Option<ServerAddress>,
    device_id: String,
}

impl Config {
    /// The session, the server address (`None` before first set-up) and the `x-device-id` value.
    #[must_use]
    pub fn new(
        session: Arc<Session>,
        base_url: Option<ServerAddress>,
        device_id: impl Into<String>,
    ) -> Self {
        Self {
            session,
            base_url,
            device_id: device_id.into(),
        }
    }
}

/// The http capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Http {
    session: Arc<Session>,
    device_id: String,
    link: Arc<Link>,
    /// When the throttled requests come back.
    turns: Turns,
    probe: AbortHandle,
}

/// The response a request ended on.
#[derive(Debug)]
struct Landed {
    wire: WireResponse,
    /// The session's access token the server refused, when a refresh and one retry may help: see
    /// [`refused_token`].
    expired: Option<Token>,
}

/// One step of a request: the first, or a redirect.
#[derive(Debug)]
struct Hop {
    method: Method,
    url: Url,
    headers: HeaderMap,
    body: Option<Bytes>,
}

/// The reachability, for a read that chooses between the server and what is saved.
impl ServerPresence for Http {
    fn is_away(&self) -> bool {
        self.reachability().current() == Reachability::Unreachable
    }

    /// A probe has the timeouts of any request, so the wait is one receive timeout at most. With
    /// no server set there is none to wait for.
    async fn confirm_away(&self) -> bool {
        self.base_url().is_some() && self.link.monitor.settled().await == Reachability::Unreachable
    }
}

impl Http {
    /// Builds the client. Without a base URL it is in the "no server" state until
    /// [`Http::set_base_url`].
    ///
    /// It spawns the reachability probe on the current tokio runtime; the task stops when the
    /// client is dropped.
    ///
    /// # Panics
    /// When it is called outside a tokio runtime.
    ///
    /// # Errors
    /// [`BuildError`] when the TLS client cannot be set up.
    pub fn build(config: Config) -> Result<Self, BuildError> {
        Ok(Self::over(config, Transport::network()?, Monitor::new()))
    }

    pub(crate) fn over(config: Config, transport: Transport, monitor: Monitor) -> Self {
        let link = Arc::new(Link {
            base: config.base_url.map_or_else(OnceLock::new, OnceLock::from),
            transport,
            monitor,
        });
        let probe = tokio::spawn(drive(Arc::clone(&link))).abort_handle();
        Self {
            session: config.session,
            device_id: config.device_id,
            link,
            turns: Turns::default(),
            probe,
        }
    }

    #[cfg(feature = "test-support")]
    pub(crate) fn link(&self) -> &Link {
        &self.link
    }

    /// The refresh call of this client, for the session (`AUTH-C15`). It holds the transport
    /// and the device id, never the client or the session, so the session can own it.
    #[must_use]
    pub fn refresh_port(&self) -> Arc<dyn RefreshPort> {
        Arc::new(HttpRefresh::new(
            Arc::clone(&self.link),
            self.device_id.clone(),
        ))
    }

    /// Whether the server answers. It is reachable until disproved, also with no server set.
    #[must_use]
    pub fn reachability(&self) -> Watch<Reachability> {
        self.link.monitor.watch()
    }

    /// The device's network changed: probe the server now.
    pub fn network_changed(&self) {
        self.link.monitor.check();
    }

    /// The app is in the foreground again: probe the server now.
    pub fn resumed(&self) {
        self.link.monitor.check();
    }

    /// The server address, `None` in the "no server" state.
    #[must_use]
    pub fn base_url(&self) -> Option<&ServerAddress> {
        self.link.base.get()
    }

    /// Whether a request for `target` goes to the server: a path, or a URL on its origin. A URL
    /// that is not valid goes nowhere.
    #[must_use]
    pub fn is_on_server(&self, target: &str) -> bool {
        target.starts_with('/')
            || parse_http(target).is_ok_and(|url| self.server_of(&url).is_some())
    }

    /// Sets the server for first set-up. It is not for a server change, which restarts the
    /// process.
    ///
    /// # Errors
    /// [`BaseUrlAlreadySet`] when a base URL is set; nothing changes.
    pub fn set_base_url(&self, address: ServerAddress) -> Result<(), BaseUrlAlreadySet> {
        self.link.base.set(address).map_err(|_| BaseUrlAlreadySet)?;
        self.link.monitor.check();
        Ok(())
    }

    /// The session a request sent now would run in, for a caller that waits before it sends one
    /// ([`RequestBuilder::for_scope`]). It can wait for a write of the secret store.
    #[must_use]
    pub fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    /// A `GET`. `target` is a path under the server address (starts with `/`) or a full URL.
    #[must_use]
    pub fn get(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::GET, target)
    }

    /// A `POST`.
    #[must_use]
    pub fn post(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::POST, target)
    }

    /// A `PUT`.
    #[must_use]
    pub fn put(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::PUT, target)
    }

    /// A `PATCH`.
    #[must_use]
    pub fn patch(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::PATCH, target)
    }

    /// A `DELETE`.
    #[must_use]
    pub fn delete(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::DELETE, target)
    }

    /// Runs a request. The generation and user are read when it starts; a result of an older
    /// session is dropped, success or failure.
    pub(crate) async fn execute(&self, spec: Spec) -> Result<Response, HttpError> {
        let scope = self.scope_for(&spec)?;
        let outcome = within(spec.deadline, exchange(self, &spec, &scope)).await;
        self.ensure_current(&scope)?;
        outcome
    }

    /// Runs a request and returns as soon as the head of the answer is in. The session scope is
    /// read when it starts, and the body is checked against it chunk by chunk.
    pub(crate) async fn execute_stream(&self, spec: Spec) -> Result<Download, HttpError> {
        let scope = self.scope_for(&spec)?;
        let outcome = within(spec.deadline, open_exchange(self, spec, &scope)).await;
        self.ensure_current(&scope)?;
        outcome.map(|opened| Download::new(opened, Arc::clone(&self.session), scope))
    }

    /// Gets a token newer than the refused one, through the session's single-flight entry.
    async fn renew_after(&self, refused: Token) -> Result<(), HttpError> {
        match self.base_url() {
            Some(base) => renew(Arc::clone(&self.session), base.origin().clone(), refused).await,
            None => Err(HttpError::NoServer),
        }
    }

    /// Only the server says anything about reachability.
    ///
    /// A reply here is the head of a response. A streamed body that fails after its head
    /// (`send_stream`) does not reach the monitor, unlike a failed `send`; the engine of the
    /// downloads maps that failure to its own retry and wait, and the next request or probe
    /// updates the monitor (#736).
    fn observe(&self, url: &Url, reply: &Reply) {
        self.server_of(url)
            .into_iter()
            .for_each(|_| self.link.monitor.observe(reply));
    }

    /// The session a request starts in, if it is one the caller takes.
    fn scope_for(&self, spec: &Spec) -> Result<RequestScope, HttpError> {
        let now = self.session.scope();
        let wanted = spec.scope.as_ref();
        wanted
            .is_none_or(|wanted| wanted.is_current(&now))
            .then_some(now)
            .ok_or(HttpError::Stale)
    }

    fn ensure_current(&self, scope: &RequestScope) -> Result<(), HttpError> {
        scope
            .is_current(&self.session.scope())
            .then_some(())
            .ok_or(HttpError::Stale)
    }

    fn resolve(&self, target: &Target) -> Result<Url, HttpError> {
        match target {
            Target::Path(path) => self
                .link
                .base
                .get()
                .map(|base| format!("{base}{path}"))
                .ok_or(HttpError::NoServer)
                .and_then(|text| parse_http(&text)),
            Target::Url(text) => parse_http(text),
        }
    }

    /// The request of a hop, and the session's access token it carries, if it carries one.
    fn sent_by(
        &self,
        hop: &Hop,
        credentials: Credentials,
    ) -> Result<(SentRequest, Option<Token>), HttpError> {
        match credentials {
            Credentials::Bare => Ok((bare_of(hop), None)),
            Credentials::Session => self.sent_with_session(hop),
        }
    }

    fn sent_with_session(&self, hop: &Hop) -> Result<(SentRequest, Option<Token>), HttpError> {
        let mut headers = self.headers_for(&hop.url, &hop.headers)?;
        let bearer = self.bearer_for(hop);
        insert_bearer(&mut headers, bearer.as_ref())?;
        let sent = SentRequest {
            method: hop.method.clone(),
            url: hop.url.clone(),
            headers,
            body: hop.body.clone(),
        };
        Ok((sent, bearer))
    }

    /// The access token a hop gets: only on the server origin, not on an excluded URL
    /// (`AUTH-C16`), and not when the caller set its own `Authorization`.
    fn bearer_for(&self, hop: &Hop) -> Option<Token> {
        self.server_of(&hop.url)
            .filter(|base| may_carry_bearer(hop, base))
            .and_then(|base| self.session.access_token_for(base.origin()))
    }

    /// Whether a 401 from this URL is refreshed and retried.
    fn retriable(&self, url: &Url) -> bool {
        self.base_url()
            .is_some_and(|base| retries_after_401(url, base))
    }

    /// The origin rule: the bearer token, the cookies and `x-device-id` go to the server origin
    /// and nowhere else, whoever set them.
    fn headers_for(&self, url: &Url, caller: &HeaderMap) -> Result<HeaderMap, HttpError> {
        let mut headers = caller.clone();
        match self.server_of(url) {
            Some(base) => self.add_server_headers(&mut headers, base.origin())?,
            None => strip_credentials(&mut headers),
        }
        headers
            .entry(REFERER)
            .or_insert(HeaderValue::from_static(REFERER_VALUE));
        Ok(headers)
    }

    /// The server address when `url` is on the server origin, under the base path or not.
    fn server_of(&self, url: &Url) -> Option<&ServerAddress> {
        self.base_url().filter(|base| is_on(base.origin(), url))
    }

    fn add_server_headers(
        &self,
        headers: &mut HeaderMap,
        origin: &ServerOrigin,
    ) -> Result<(), HttpError> {
        keep_or_insert(
            headers,
            platform_header(),
            HeaderValue::from_static(CLIENT_PLATFORM),
        );
        insert_secret(
            headers,
            HeaderName::from_static(DEVICE_ID_HEADER),
            Some(self.device_id.as_bytes()),
        )?;
        let jar = self.session.cookies_for(origin);
        insert_secret(
            headers,
            COOKIE,
            jar.as_ref().map(gatuno_session::Secret::expose),
        )
    }
}

impl Drop for Http {
    fn drop(&mut self) {
        self.probe.abort();
    }
}

impl Link {
    /// Asks the health endpoint. It goes straight to the transport, so it carries no token, no
    /// cookie and no device id, never refreshes a token and is not observed as a request.
    pub async fn probe(&self, base: &ServerAddress) -> Health {
        let url = parse_http(&format!("{base}{}", endpoint::HEALTH_LIVENESS));
        match url {
            Ok(first) => probe_from(&self.transport, first).await,
            Err(_) => Health::Missed,
        }
    }
}

impl Link {
    /// Sends a request to the server and follows the redirects that stay on it, so nothing but
    /// the server answers for it. Every reply counts for reachability.
    ///
    /// # Errors
    /// The [`TransportFailure`] of the call. `Ok(None)` when there is no answer of the server: a
    /// redirect off it, or a chain that did not end.
    pub async fn ask_server(
        &self,
        base: &ServerOrigin,
        request: SentRequest,
    ) -> Result<Option<WireResponse>, TransportFailure> {
        ask_from(self, base, request).await
    }
}

async fn ask_from(
    link: &Link,
    base: &ServerOrigin,
    request: SentRequest,
) -> Result<Option<WireResponse>, TransportFailure> {
    let mut hop = Hop {
        method: request.method,
        url: request.url,
        headers: request.headers,
        body: request.body,
    };
    for _redirect in 0..=MAX_REDIRECTS {
        let reply = link.transport.send(as_sent(&hop)).await;
        link.monitor.observe(&reply);
        let wire = reply?;
        match redirect(&hop, wire.status, &wire.headers) {
            Some(next) if is_on(base, &next.url) => hop = next,
            Some(_) => return Ok(None),
            None => return Ok(Some(wire)),
        }
    }
    Ok(None)
}

fn as_sent(hop: &Hop) -> SentRequest {
    SentRequest {
        method: hop.method.clone(),
        url: hop.url.clone(),
        headers: hop.headers.clone(),
        body: hop.body.clone(),
    }
}

fn is_on(base: &ServerOrigin, url: &Url) -> bool {
    ServerOrigin::new(&url.origin().ascii_serialization()).is_ok_and(|origin| origin == *base)
}

/// The probe and the redirects it follows.
async fn probe_from(transport: &Transport, url: Url) -> Health {
    let mut hop = Hop {
        method: Method::GET,
        url,
        headers: HeaderMap::new(),
        body: None,
    };
    for _redirect in 0..=MAX_REDIRECTS {
        let reply = transport.send(bare(&hop)).await;
        match reply.map(|wire| (redirect(&hop, wire.status, &wire.headers), health_of(&wire))) {
            Ok((Some(next), _)) if is_downgrade(&hop.url, &next.url) => return Health::Missed,
            Ok((Some(next), _)) => hop = next,
            Ok((None, health)) => return health,
            Err(_) => return Health::Missed,
        }
    }
    Health::Missed
}

/// A probe request: the `Referer` and nothing else.
fn bare(hop: &Hop) -> SentRequest {
    let mut headers = HeaderMap::new();
    headers.insert(REFERER, HeaderValue::from_static(REFERER_VALUE));
    SentRequest {
        method: hop.method.clone(),
        url: hop.url.clone(),
        headers,
        body: None,
    }
}

/// A [`Credentials::Bare`] request: the caller's headers except the ones that name a
/// credential, and the `Referer`.
fn bare_of(hop: &Hop) -> SentRequest {
    let mut headers = hop.headers.clone();
    strip_credentials(&mut headers);
    headers
        .entry(REFERER)
        .or_insert(HeaderValue::from_static(REFERER_VALUE));
    SentRequest {
        method: hop.method.clone(),
        url: hop.url.clone(),
        headers,
        body: hop.body.clone(),
    }
}

/// The next hop when the request may follow the redirect: not to another origin of a
/// [`Reach::SameOrigin`] request, and not from https to http unless allowed.
fn permitted(spec: &Spec, from: &Hop, next: Hop) -> Result<Hop, HttpError> {
    let off_origin = spec.reach == Reach::SameOrigin && from.url.origin() != next.url.origin();
    let downgrade = spec.downgrade == Downgrade::Refused && is_downgrade(&from.url, &next.url);
    if off_origin && is_upgrade_of_host(&from.url, &next.url) {
        Err(HttpError::UpgradeRefused {
            port: next.url.port(),
        })
    } else if off_origin || downgrade {
        Err(HttpError::RedirectRefused)
    } else {
        Ok(next)
    }
}

/// http to https of the same host.
fn is_upgrade_of_host(before: &Url, after: &Url) -> bool {
    before.scheme() == "http" && after.scheme() == "https" && before.host() == after.host()
}

fn is_downgrade(before: &Url, after: &Url) -> bool {
    before.scheme() == "https" && after.scheme() == "http"
}

/// Runs `work` for at most `deadline`, if there is one.
async fn within<T>(
    deadline: Option<Duration>,
    work: impl Future<Output = Result<T, HttpError>>,
) -> Result<T, HttpError> {
    match deadline {
        Some(total) => tokio::time::timeout(total, work)
            .await
            .unwrap_or(Err(HttpError::DeadlineExceeded)),
        None => work.await,
    }
}

fn health_of(wire: &WireResponse) -> Health {
    if wire.status == StatusCode::TOO_MANY_REQUESTS {
        Health::Throttled
    } else if wire.status.is_success() {
        Health::Passed
    } else {
        Health::Missed
    }
}

/// The request, and after an answer that refuses the session's token ([`refused_token`]) one refresh
/// and one retry of the whole request, body included: the server did not act on the refused one.
async fn exchange(http: &Http, spec: &Spec, scope: &RequestScope) -> Result<Response, HttpError> {
    let mut run = Run::new(http, spec, scope)?;
    let first = follow(&mut run).await?;
    let Some(refused) = first.expired else {
        return finish(first.wire, spec);
    };
    http.ensure_current(scope)?;
    if let Err(error) = http.renew_after(refused).await {
        return not_renewed(first.wire, spec.accepts, error);
    }
    let second = follow(&mut run).await?;
    if body_refused(spec, &second.wire) {
        // The new token was refused too: the same answer as a second 401.
        return Err(HttpError::from_status(
            StatusCode::UNAUTHORIZED.as_u16(),
            None,
        ));
    }
    finish(second.wire, spec)
}

/// A refusal whose token was not renewed. A caller that takes any status gets a 401 itself when the
/// renewal may work later: the server refused the request, which a transient failure of the
/// request would not say. It does not get a 403: with a newer token the answer may be another.
fn not_renewed(
    wire: WireResponse,
    accepts: Accepts,
    error: HttpError,
) -> Result<Response, HttpError> {
    let believed = wire.status != StatusCode::FORBIDDEN;
    if believed && accepts == Accepts::Any && error == HttpError::Transient {
        Ok(Response::new(wire))
    } else {
        Err(error)
    }
}

/// [`exchange`] for a body that is read by the caller: the same refresh and redirect rules.
async fn open_exchange(http: &Http, spec: Spec, scope: &RequestScope) -> Result<Opened, HttpError> {
    let first = follow_open(http, &spec, scope).await?;
    let Some(refused) = first.expired else {
        return finish_open(first.opened);
    };
    http.ensure_current(scope)?;
    http.renew_after(refused).await?;
    finish_open(follow_open(http, &spec, scope).await?.opened)
}

/// The response a streamed request ended on.
#[derive(Debug)]
struct Opening {
    opened: Opened,
    expired: Option<Token>,
}

async fn follow_open(http: &Http, spec: &Spec, scope: &RequestScope) -> Result<Opening, HttpError> {
    let mut hop = first_hop(http, spec)?;
    for _redirect in 0..=MAX_REDIRECTS {
        let (sent, bearer) = http.sent_by(&hop, spec.credentials)?;
        // After the token was read, so the token of a later user is never sent for this one.
        http.ensure_current(scope)?;
        let bearer = bearer.filter(|_| http.retriable(&hop.url));
        let reply = http.link.transport.open(sent, spec.timeouts).await;
        http.observe(
            &hop.url,
            &reply.as_ref().map(Opened::head).map_err(|failure| *failure),
        );
        let opened = reply?;
        match redirect(&hop, opened.status, &opened.headers) {
            Some(next) => hop = permitted(spec, &hop, next)?,
            None => return Ok(landed((http, spec), opened, bearer)),
        }
    }
    Err(HttpError::TooManyRedirects)
}

fn landed(asked: (&Http, &Spec), opened: Opened, bearer: Option<Token>) -> Opening {
    let answer = (opened.status, &opened.headers);
    let expired = bearer.filter(|token| refused_token(asked, answer, token));
    Opening { opened, expired }
}

/// Whether an answer refuses `token` itself, so that a newer one may get another: a 401, or a 403
/// that may be meant for a guest. The api answers a request whose token has expired as a guest's
/// on the routes a guest can use, so a 403 is believed only when the token was good (#946).
///
/// Only for a request that changes nothing. The routes of the api that change something take no
/// guest and answer an expired token with a 401.
///
/// `POST /chapters/batch/data` is a read that takes a guest: its method says nothing of that, so
/// the caller says it with [`RequestBuilder::reading`](crate::request::RequestBuilder::reading).
fn refused_token(
    (http, spec): (&Http, &Spec),
    (status, headers): (StatusCode, &HeaderMap),
    token: &Token,
) -> bool {
    let reads = spec.method.is_safe() || spec.effect == Effect::Read;
    let as_guest = status == StatusCode::FORBIDDEN && reads;
    status == StatusCode::UNAUTHORIZED
        || (as_guest && http.session.is_at_its_end(token, server_secs(headers)))
}

/// The time of the server when it answered, in seconds since the Unix epoch.
fn server_secs(headers: &HeaderMap) -> Option<u64> {
    let since = server_time(headers)?.duration_since(UNIX_EPOCH).ok()?;
    Some(since.as_secs())
}

fn first_hop(http: &Http, spec: &Spec) -> Result<Hop, HttpError> {
    Ok(Hop {
        url: http.resolve(&spec.target)?,
        method: spec.method.clone(),
        headers: spec.headers.clone(),
        body: spec.body.clone(),
    })
}

fn finish_open(opened: Opened) -> Result<Opened, HttpError> {
    if opened.status.is_success() {
        Ok(opened)
    } else {
        Err(refusal(opened.status, &opened.headers))
    }
}

/// One request on its way: what it is, the session it runs in and the repeats it has left.
#[derive(Debug)]
struct Run<'run> {
    http: &'run Http,
    spec: &'run Spec,
    scope: &'run RequestScope,
    patience: Patience,
}

impl<'run> Run<'run> {
    fn new(
        http: &'run Http,
        spec: &'run Spec,
        scope: &'run RequestScope,
    ) -> Result<Self, HttpError> {
        let url = http.resolve(&spec.target)?;
        Ok(Self {
            http,
            spec,
            scope,
            patience: Patience::new((spec.repeats, spec.waiting), &url, spec.deadline),
        })
    }

    /// When a throttled answer is asked for again; `None` for any other, and when it is given up.
    fn repeat_at(&mut self, wire: &WireResponse) -> Option<Turn<'run>> {
        let named = refused_by_limit(self.spec, wire).then(|| wait_named(&wire.headers))?;
        self.patience.next_turn(named, &self.http.turns)
    }

    /// Sends one hop. The token it carries is returned when a refusal may be worth a refresh.
    async fn send(&self, hop: &Hop) -> Result<(WireResponse, Option<Token>), HttpError> {
        let http = self.http;
        let (sent, bearer) = http.sent_by(hop, self.spec.credentials)?;
        // After the token was read, so the token of a later user is never sent for this one.
        http.ensure_current(self.scope)?;
        let bearer = bearer.filter(|_| http.retriable(&hop.url));
        let limits = limits_of(self.spec);
        let reply = http.link.transport.send_within(sent, limits).await;
        http.observe(&hop.url, &reply);
        Ok((reply?, bearer))
    }

    /// Waits for `turn`, or fails as soon as the session is over. It keeps its place in the
    /// line until then, and no lock.
    async fn wait_for(&self, turn: Turn<'run>) -> Result<(), HttpError> {
        tokio::select! {
            () = session_over(self.http, self.scope) => Err(HttpError::Stale),
            () = sleep_until(turn.moment()) => Ok(()),
        }
    }
}

/// Ends when the session of `scope` is over. The client holds the session, so `changed` always
/// waits.
async fn session_over(http: &Http, scope: &RequestScope) {
    let mut states = http.session.auth_state();
    while http.ensure_current(scope).is_ok() {
        states.changed().await;
    }
}

/// Sends the hops of a request. A throttled hop is sent again by itself and not with the ones
/// before it, which the server did run.
async fn follow(run: &mut Run<'_>) -> Result<Landed, HttpError> {
    let mut hop = first_hop(run.http, run.spec)?;
    for _redirect in 0..=MAX_REDIRECTS {
        let (wire, bearer) = answer_to(run, &hop).await?;
        match redirect(&hop, wire.status, &wire.headers) {
            Some(next) => hop = permitted(run.spec, &hop, next)?,
            None => return Ok(land(run, wire, bearer)),
        }
    }
    Err(HttpError::TooManyRedirects)
}

/// The answer to one hop, after the repeats of a throttled one.
async fn answer_to(
    run: &mut Run<'_>,
    hop: &Hop,
) -> Result<(WireResponse, Option<Token>), HttpError> {
    loop {
        let (wire, bearer) = run.send(hop).await?;
        match run.repeat_at(&wire) {
            Some(turn) => run.wait_for(turn).await?,
            None => return Ok((wire, bearer)),
        }
    }
}

/// Whether a limit of requests refused this one: a 429, or what a GraphQL answer says instead.
fn refused_by_limit(spec: &Spec, wire: &WireResponse) -> bool {
    wire.status == StatusCode::TOO_MANY_REQUESTS || throttled_in_body(spec, wire)
}

fn throttled_in_body(spec: &Spec, wire: &WireResponse) -> bool {
    spec.refusal == Refusal::StatusOrBody && wire.status.is_success() && is_throttled(&wire.body)
}

const fn limits_of(spec: &Spec) -> Limits {
    Limits {
        max_body: spec.max_body,
        timeouts: spec.timeouts,
    }
}

/// Not an excluded URL, and the caller set no `Authorization` of its own.
fn may_carry_bearer(hop: &Hop, base: &ServerAddress) -> bool {
    !hop.headers.contains_key(AUTHORIZATION) && carries_bearer(&hop.url, base)
}

/// A 2xx answer of a call that reads refusals in the body, and does.
fn body_refused(spec: &Spec, wire: &WireResponse) -> bool {
    spec.refusal == Refusal::StatusOrBody
        && wire.status.is_success()
        && is_unauthenticated(&wire.body)
}

fn land(run: &Run<'_>, wire: WireResponse, bearer: Option<Token>) -> Landed {
    let answer = (wire.status, &wire.headers);
    let expired = bearer.filter(|token| {
        body_refused(run.spec, &wire) || refused_token((run.http, run.spec), answer, token)
    });
    Landed { wire, expired }
}

fn parse_http(text: &str) -> Result<Url, HttpError> {
    Url::parse(text)
        .ok()
        .filter(is_http)
        .ok_or(HttpError::InvalidRequest)
}

fn is_http(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

const fn platform_header() -> HeaderName {
    HeaderName::from_static(CLIENT_PLATFORM_HEADER)
}

fn keep_or_insert(headers: &mut HeaderMap, name: HeaderName, value: HeaderValue) {
    headers.entry(name).or_insert(value);
}

/// Sets a header the caller did not set, marked sensitive so it is not shown in a debug print.
/// `None` sets nothing.
fn insert_secret(
    headers: &mut HeaderMap,
    name: HeaderName,
    value: Option<&[u8]>,
) -> Result<(), HttpError> {
    let Some(bytes) = value else {
        return Ok(());
    };
    let mut secret = HeaderValue::from_bytes(bytes).map_err(|_| HttpError::InvalidRequest)?;
    secret.set_sensitive(true);
    keep_or_insert(headers, name, secret);
    Ok(())
}

fn insert_bearer(headers: &mut HeaderMap, token: Option<&Token>) -> Result<(), HttpError> {
    let bearer = token.map(|token| [b"Bearer ", token.expose().as_bytes()].concat());
    insert_secret(headers, AUTHORIZATION, bearer.as_deref())
}

fn strip_credentials(headers: &mut HeaderMap) {
    headers.remove(AUTHORIZATION);
    headers.remove(COOKIE);
    headers.remove(HeaderName::from_static(DEVICE_ID_HEADER));
}

/// The next hop when the response redirects to an http or https URL.
fn redirect(hop: &Hop, status: StatusCode, headers: &HeaderMap) -> Option<Hop> {
    let status = status.as_u16();
    let follows = matches!(status, 301 | 302 | 303 | 307 | 308);
    let location = headers.get(LOCATION)?.to_str().ok()?;
    let url = hop.url.join(location).ok().filter(is_http)?;
    follows.then(|| rewrite(hop, status, url))
}

fn rewrite(hop: &Hop, status: u16, url: Url) -> Hop {
    let mut headers = hop.headers.clone();
    let get = becomes_get(status, &hop.method);
    if get {
        headers.remove(CONTENT_TYPE);
        headers.remove(CONTENT_LENGTH);
    }
    Hop {
        method: if get { Method::GET } else { hop.method.clone() },
        url,
        headers,
        body: if get { None } else { hop.body.clone() },
    }
}

fn becomes_get(status: u16, method: &Method) -> bool {
    match status {
        303 => *method != Method::HEAD && *method != Method::GET,
        301 | 302 => *method == Method::POST,
        _ => false,
    }
}

fn finish(wire: WireResponse, spec: &Spec) -> Result<Response, HttpError> {
    if throttled_in_body(spec, &wire) {
        Err(refusal(StatusCode::TOO_MANY_REQUESTS, &wire.headers))
    } else if wire.status.is_success() || spec.accepts == Accepts::Any {
        Ok(Response::new(wire))
    } else {
        Err(refusal(wire.status, &wire.headers))
    }
}

/// The failure for a status outside 2xx, with the wait of a 429.
fn refusal(status: StatusCode, headers: &HeaderMap) -> HttpError {
    let limited = status == StatusCode::TOO_MANY_REQUESTS;
    let wait = limited.then(|| wait_named(headers)).flatten();
    HttpError::from_status(status.as_u16(), wait)
}
