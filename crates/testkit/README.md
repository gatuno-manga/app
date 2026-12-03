# gatuno-testkit

Test fixtures for the Gatuno Rust workspace. Dev-dependency only: never depend
on it from `[dependencies]`.

| Fixture | What it gives you |
| --- | --- |
| `HttpMock` | A wiremock server on a random loopback port (plain HTTP); mount stubs on `server()` with the re-exported `gatuno_testkit::wiremock`. |
| `MqttBroker` | An in-process rumqttd broker: `start_plain()` or `start_tls()`; `addr()` and, for TLS, `ca_pem()` for clients to trust. |
| `TestCa` | A generated CA and a server certificate for `localhost` / `127.0.0.1`, as PEM strings. |
| `TempSqlite` | An empty database file in a temp directory, removed on drop. Path only, so the store crate picks its own driver. |
| `block_on` | Runs a future on a multi-thread tokio runtime. Use it instead of `#[tokio::test]`, which expands to an `allow` the workspace lints forbid. |

Usage examples live in `crates/core/tests/`.

## Notes

- Fixtures bind only loopback and never use fixed ports.
- rumqttd cannot be stopped: a broker's thread lives until the test process
  exits (each has its own port, so they do not interfere).
- Lints forbid `panic` in functions returning `Result`, so write scenarios that
  return what they observed and assert in the `#[test]` function.
- `rumqttd` pulls an older dependency stack; the resulting duplicate crates
  are listed in `clippy.toml` with the reason.
- Only plain HTTP is mocked. HTTPS trust tests (#426) will need their own
  listener; `TestCa` is the starting point.
