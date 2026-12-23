//! Benchmark of one request through the client over reqwest, against the `HttpMock` of the
//! testkit (#648).
//!
//! Real sockets on loopback, plain http, a connection that is kept alive: the time is the
//! client (origin rule, credentials, error mapping), reqwest and hyper, and the mock server.
//! No TLS handshake and no network are in it. Run it with `just rust-bench`;
//! `just rust-bench-check` runs it once, as a test.

use std::error::Error;

use divan::Bencher;
use gatuno_core::ServerAddress;
use gatuno_http::{BuildError, Config, Http, HttpError, Response};
use gatuno_testkit::bench::{counted, verdict};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, TestkitError, runtime, signed_in_session};
use tokio::runtime::Runtime;

const ROUTE: &str = "/api/books";
/// The size of the answer: a page of a book list is a few KiB of JSON.
const BODY_BYTES: usize = 4096;

fn main() -> Result<(), TestkitError> {
    divan::main();
    verdict()
}

/// A mock that answers [`ROUTE`], and a client signed in on it.
struct Rig {
    // Dropped first, while the runtime its probe runs on is alive.
    client: Http,
    _api: HttpMock,
    runtime: Runtime,
}

impl Rig {
    fn new() -> Result<Self, Box<dyn Error>> {
        let runtime = runtime()?;
        let api = runtime.block_on(serving());
        let address = ServerAddress::new(&api.uri())?;
        let session = signed_in_session(address.origin())?;
        let config = Config::new(session, Some(address), "device-1");
        let client = built(&runtime, config)?;
        Ok(Self {
            client,
            _api: api,
            runtime,
        })
    }

    /// One GET. An answer that is not a success is an error of the client.
    fn get(&self) -> Result<Response, HttpError> {
        self.runtime.block_on(self.client.get(ROUTE).send())
    }
}

/// The client spawns its probe on the runtime it is built in.
fn built(runtime: &Runtime, config: Config) -> Result<Http, BuildError> {
    let _context = runtime.enter();
    Http::build(config)
}

async fn serving() -> HttpMock {
    let api = HttpMock::start().await;
    let body = format!("\"{}\"", "x".repeat(BODY_BYTES));
    Mock::given(method("GET"))
        .and(path(ROUTE))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(api.server())
        .await;
    api
}

/// A signed-in GET of a 4 KiB JSON answer. The mock records every request it gets, so the
/// number of iterations is fixed: 100 samples of 20 requests.
#[divan::bench(sample_count = 100, sample_size = 20)]
fn get_from_the_local_mock(bencher: Bencher<'_, '_>) {
    let Some(rig) = counted(Rig::new()) else {
        return;
    };
    bencher.bench_local(|| counted(rig.get()));
}
