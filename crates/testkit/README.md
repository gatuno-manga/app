# gatuno-testkit

Test fixtures for the Gatuno Rust workspace. Dev-dependency only: never depend
on it from `[dependencies]`.

| Fixture | What it gives you |
| --- | --- |
| `HttpMock` | A wiremock server on a random loopback port (plain HTTP); mount stubs on `server()` with the re-exported `gatuno_testkit::wiremock`. `reset()` forgets the stubs and the recorded requests in the middle of a test and keeps the health endpoint; clippy refuses the `reset()` of wiremock, which drops it. A request with a method the api does not have for its path (`api_methods`, the routes of api v2.7.0) gets a 404 whatever is mounted, and the test fails when the mock is dropped (#977). |
| `recorded`, `recorded_with`, `recorded_first` | What a real api answered, from `recorded/`: the start of a fixture, with the values the test is about in place of the recorded ones. A field the api does not send is refused. `tool/contract/run.sh --record` writes the files; never edit one. A body written by hand says why it is: an answer the recording cannot get, or one that is wrong on purpose. |
| `MqttBroker` | An in-process rumqttd broker: `start_plain()` or `start_tls()`; `addr()` and, for TLS, `ca_pem()` for clients to trust. |
| `HttpsListener` | An HTTPS server (HTTP/1.1 over TLS) on a random loopback port: `start(&ca, host, script)` gives it a certificate the `TestCa` issues for `host` only; the script answers each request with a `ScriptedResponse`. `addr()`, `uri()` and `ca_pem()` for the client, `received()` for the requests that passed the handshake, `refusal().await` for the next handshake that did not complete and the alert the client gave (`Refusal::UnknownIssuer`, `Refusal::BadCertificate`, `Refusal::OutsideValidity`). `start_dated(&ca, (host, validity), script)` gives it a certificate that has expired or is not valid yet. `start_demanding_client_certificate(&ca, host, script)` is a TLS 1.3 server that demands a client certificate (`Refusal::NoClientCertificate` when the client has none). It stops on drop. |
| `FixedReplyListener` | A TCP server on a random loopback port that is not a TLS server: it waits for the first bytes of each connection, answers with the bytes given to `start(reply)` and closes. `answered().await` gives the first bytes of the client on the next connection that got the whole reply. For what a TLS client meets in place of a handshake: a plain HTTP answer, or a TLS alert. It stops on drop. |
| `TestCa` | A generated CA and a server certificate for `localhost` / `127.0.0.1`, as PEM strings; `issue(host)` signs a certificate for another DNS name or IP address and refuses anything else. `issue_dated(host, validity)` does the same with fixed dates in the past (`Validity::Expired`) or the future (`Validity::NotYetValid`). Each CA has its own subject name, so a client that trusts one does not know the issuer of another's certificates. |
| `TempSqlite` | An empty database file in a temp directory, removed on drop. Path only, so the store crate picks its own driver. |
| `block_on_paused` | Runs a future on a current-thread runtime with the clock paused from the start; `gatuno_testkit::time` re-exports `advance`, `sleep`, `timeout` and `Instant`. |
| `block_on` | Runs a future on a multi-thread tokio runtime. Use it instead of `#[tokio::test]`, which expands to an `allow` the workspace lints forbid. |
| `runtime` | The runtime of `block_on`, for a benchmark that builds it once and runs many futures on it. |
| `bench::counted`, `bench::verdict` | The failure count of a benchmark: every result goes through `counted`, and `main` ends with `verdict`, which fails the process when one was an error. |

Usage examples live in `crates/core/tests/`.

## Notes

- Fixtures bind only loopback and never use fixed ports.
- rumqttd cannot be stopped: a broker's thread lives until the test process
  exits (each has its own port, so they do not interfere).
- Lints forbid `panic` in functions returning `Result`, so write scenarios that
  return what they observed and assert in the `#[test]` function.
- `MqttBroker` accepts every client and has no login. rumqttd closes a
  connection it does not accept without answering it, so a test of a broker
  that rejects the connect with a return code uses a listener of its own
  (`crates/capabilities/realtime/tests/broker.rs`).
- `rumqttd` pulls an older dependency stack; the resulting duplicate crates
  are listed in `clippy.toml` with the reason.
- `HttpMock` is plain HTTP; `HttpsListener` is the HTTPS fixture (#562). Start
  it inside `block_on`: it runs on the runtime of the test. A client trusts
  its CA only through a `test-roots` constructor (see below); usage is in
  `crates/capabilities/http/tests/tls.rs`. A test of a refused certificate
  asserts `refusal()` too: the client's typed error alone does not say why the
  certificate was refused.
- The listener uses tokio-rustls on the rustls version reqwest builds, beside
  the older one of `rumqttd`; the duplicates are listed in `clippy.toml`.

## Test-support rules

- **Paused time.** Use `block_on_paused` for a test about timers, backoff or
  timeouts: a sleep of an hour completes at once and `time::advance` moves the
  clock by an exact duration. Use `block_on` for everything else. `test-util`
  is enabled only in this crate's manifest.
- **No fixture under paused time.** With the clock paused, tokio advances time
  whenever the runtime is idle, so a reqwest timeout against `HttpMock` or a
  client of `MqttBroker` can fire early. A test with controlled time uses an
  injected clock or a fake transport.
- **Fakes and scripted ports from `tests/` only.** This crate depends on the
  crate that owns a trait (`gatuno-session`, `gatuno-device`, `gatuno-store`),
  and that crate dev-depends on this one. An in-file `#[cfg(test)]` module is
  compiled into a second copy of the crate, where the trait is a different
  type from the one the fake implements. A test under `tests/` links the one
  normal copy. `arch-lint.toml` (`testkit-only-in-tests`) fails
  `just rust-arch` when `crates/**/src/**` imports `gatuno_testkit`. A scripted
  port that only one crate needs lives in that crate's `tests/` directory;
  neither kind is ever in `src/`.
- **No fake of a concrete capability crate.** A test above the capability tier
  uses the real crate over the fixtures (`HttpMock`, `MqttBroker`, the fake
  secret store) or a test constructor that the capability crate provides.
- **The `test-support` feature.** Every capability crate declares
  `test-support = []`, off by default, with that exact name. Test constructors
  (public functions taking ports and start values) and every other item in
  `src/` that exists for tests (a scripted transport, call recorders) are behind
  `#[cfg(feature = "test-support")]`, never `#[cfg(test)]`, because another
  crate's tests call them. Enable it from `[dev-dependencies]` only:

  ```toml
  # a crate's own tests/: a dev-dependency on itself
  [dev-dependencies]
  gatuno-http = { path = ".", features = ["test-support"] }
  # a dependant's tests/: a dev-dependency on the capability crate
  [dev-dependencies]
  gatuno-http = { path = "../http", features = ["test-support"] }
  ```

  Never put it in `[dependencies]` or `[build-dependencies]`: `just
  rust-feature-guard` (part of `just rust-check`) fails when the release build
  of `gatuno-ffi` resolves `test-support`, `test-roots` or `test-util`.
- **The `test-roots` feature.** A crate that verifies server certificates
  (`gatuno-http`, `gatuno-realtime`) accepts extra root certificates
  only in a constructor behind `test-roots = []`, off by default, with that
  exact name (#331 decision 35). No manifest enables it, `[dev-dependencies]`
  included: `just rust-test` runs the tests of every workspace crate that
  declares the feature again with `--features test-roots`, so a TLS test starts
  with `#![cfg(feature = "test-roots")]` and runs only there. To run one by
  hand: `cargo test -p gatuno-http --features test-roots --test tls`. It is not
  a trust hook: no runtime switch, no setter, no configuration field. The same
  guard keeps it out of the release build, and `just rust-feature-guard-test`
  shows the guard failing on the fixtures of `tool/fixtures/release-features/`.
