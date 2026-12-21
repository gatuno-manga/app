//! The client: the origin rule, the redirect loop, the generation rule and the error mapping.

use std::sync::{Arc, OnceLock};

use bytes::Bytes;
use gatuno_core::{RequestScope, ServerOrigin};
use gatuno_session::Session;
use http::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, LOCATION, REFERER};
use http::{HeaderMap, HeaderName, HeaderValue, Method};
use url::Url;

use crate::constants::{
    CLIENT_PLATFORM, CLIENT_PLATFORM_HEADER, DEVICE_ID_HEADER, MAX_REDIRECTS,
    REFERER as REFERER_VALUE,
};
use crate::error::{BaseUrlAlreadySet, BuildError, HttpError};
use crate::request::{RequestBuilder, Spec, Target};
use crate::response::Response;
use crate::transport::{SentRequest, Transport, WireResponse};

/// What the client is built from, all values: `Core` (#380) reads the bootstrap file and the
/// device id and passes them in. This crate reads no file.
#[derive(Debug, Clone)]
pub struct Config {
    session: Arc<Session>,
    base_url: Option<ServerOrigin>,
    device_id: String,
}

impl Config {
    /// The session, the server origin (`None` before first set-up) and the `x-device-id` value.
    #[must_use]
    pub fn new(
        session: Arc<Session>,
        base_url: Option<ServerOrigin>,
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
    base: OnceLock<ServerOrigin>,
    device_id: String,
    transport: Transport,
}

/// One step of a request: the first, or a redirect.
#[derive(Debug)]
struct Hop {
    method: Method,
    url: Url,
    headers: HeaderMap,
    body: Option<Bytes>,
}

impl Http {
    /// Builds the client. Without a base URL it is in the "no server" state until
    /// [`Http::set_base_url`].
    ///
    /// # Errors
    /// [`BuildError`] when the TLS client cannot be set up.
    pub fn build(config: Config) -> Result<Self, BuildError> {
        Ok(Self::over(config, Transport::network()?))
    }

    pub(crate) fn over(config: Config, transport: Transport) -> Self {
        Self {
            session: config.session,
            base: config.base_url.map_or_else(OnceLock::new, OnceLock::from),
            device_id: config.device_id,
            transport,
        }
    }

    #[cfg(feature = "test-support")]
    pub(crate) const fn transport(&self) -> &Transport {
        &self.transport
    }

    /// The server origin, `None` in the "no server" state.
    #[must_use]
    pub fn base_url(&self) -> Option<&ServerOrigin> {
        self.base.get()
    }

    /// Sets the server for first set-up. It is not for a server change, which restarts the
    /// process.
    ///
    /// # Errors
    /// [`BaseUrlAlreadySet`] when a base URL is set; nothing changes.
    pub fn set_base_url(&self, origin: ServerOrigin) -> Result<(), BaseUrlAlreadySet> {
        self.base.set(origin).map_err(|_| BaseUrlAlreadySet)
    }

    /// A `GET`. `target` is a path of the server (starts with `/`) or a full URL.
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
        let scope = self.session.scope();
        let outcome = follow(self, spec, &scope).await;
        self.ensure_current(&scope)?;
        outcome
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
                .base
                .get()
                .map(|base| format!("{base}{path}"))
                .ok_or(HttpError::NoServer)
                .and_then(|text| parse_http(&text)),
            Target::Url(text) => parse_http(text),
        }
    }

    fn sent_by(&self, hop: &Hop) -> Result<SentRequest, HttpError> {
        Ok(SentRequest {
            method: hop.method.clone(),
            url: hop.url.clone(),
            headers: self.headers_for(&hop.url, &hop.headers)?,
            body: hop.body.clone(),
        })
    }

    /// The origin rule: the bearer token, the cookies and `x-device-id` go to the server origin
    /// and nowhere else, whoever set them.
    fn headers_for(&self, url: &Url, caller: &HeaderMap) -> Result<HeaderMap, HttpError> {
        let mut headers = caller.clone();
        match self.server_origin_of(url) {
            Some(origin) => self.add_server_headers(&mut headers, &origin)?,
            None => strip_credentials(&mut headers),
        }
        headers
            .entry(REFERER)
            .or_insert(HeaderValue::from_static(REFERER_VALUE));
        Ok(headers)
    }

    /// The origin of `url` when it is the server's.
    fn server_origin_of(&self, url: &Url) -> Option<ServerOrigin> {
        ServerOrigin::new(&url.origin().ascii_serialization())
            .ok()
            .filter(|origin| self.base.get() == Some(origin))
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
        let bearer = self
            .session
            .access_token_for(origin)
            .map(|token| [b"Bearer ", token.expose().as_bytes()].concat());
        insert_secret(headers, AUTHORIZATION, bearer.as_deref())?;
        let jar = self.session.cookies_for(origin);
        insert_secret(
            headers,
            COOKIE,
            jar.as_ref().map(gatuno_session::Secret::expose),
        )
    }
}

async fn follow(http: &Http, spec: Spec, scope: &RequestScope) -> Result<Response, HttpError> {
    let mut hop = Hop {
        url: http.resolve(&spec.target)?,
        method: spec.method,
        headers: spec.headers,
        body: spec.body,
    };
    for _redirect in 0..=MAX_REDIRECTS {
        http.ensure_current(scope)?;
        let wire = http.transport.send(http.sent_by(&hop)?).await?;
        match redirect(&hop, &wire) {
            Some(next) => hop = next,
            None => return finish(wire),
        }
    }
    Err(HttpError::TooManyRedirects)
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

fn strip_credentials(headers: &mut HeaderMap) {
    headers.remove(AUTHORIZATION);
    headers.remove(COOKIE);
    headers.remove(HeaderName::from_static(DEVICE_ID_HEADER));
}

/// The next hop when the response redirects to an http or https URL.
fn redirect(hop: &Hop, wire: &WireResponse) -> Option<Hop> {
    let status = wire.status.as_u16();
    let follows = matches!(status, 301 | 302 | 303 | 307 | 308);
    let location = wire.headers.get(LOCATION)?.to_str().ok()?;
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

fn finish(wire: WireResponse) -> Result<Response, HttpError> {
    if wire.status.is_success() {
        Ok(Response::new(wire))
    } else {
        Err(HttpError::from_status(wire.status.as_u16()))
    }
}
