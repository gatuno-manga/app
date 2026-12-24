use std::collections::{HashMap, HashSet};
use std::fs::write as write_file;
use std::iter::repeat_with;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rumqttd::{Broker, Config, ConnectionSettings, RouterConfig, ServerSettings, TlsConfig};
use tempfile::TempDir;

use crate::{TestCa, TestkitError};

const ATTEMPTS: usize = 3;
/// Draws of a free port before the reservation gives up; each one is a fresh port of the OS.
const PORT_ATTEMPTS: usize = 1000;
const READY_TIMEOUT: Duration = Duration::from_secs(5);
const READY_POLL: Duration = Duration::from_millis(20);

/// An in-process MQTT 3.1.1 broker on a random loopback port.
///
/// rumqttd has no graceful shutdown: the broker thread is detached and lives
/// until the test process exits. Every instance has its own port, so leaked
/// brokers never interfere with each other.
#[derive(Debug)]
pub struct MqttBroker {
    addr: SocketAddr,
    ca_pem: Option<String>,
    // Kept for debugging a failed run; rumqttd reads the files only at start-up.
    _cert_dir: Option<TempDir>,
}

/// Certificate files written for the TLS listener.
struct TlsFiles {
    dir: TempDir,
    config: TlsConfig,
    ca_pem: String,
}

impl MqttBroker {
    /// Starts a broker that accepts plain TCP connections.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::BrokerNotReady`] when no attempt became ready.
    pub fn start_plain() -> Result<Self, TestkitError> {
        let addr = launch(None)?;
        Ok(Self {
            addr,
            ca_pem: None,
            _cert_dir: None,
        })
    }

    /// Starts a broker that accepts TLS connections only, with a freshly
    /// generated certificate valid for `localhost` and `127.0.0.1`.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError`] when certificate generation, writing the
    /// files or starting the broker fails.
    pub fn start_tls() -> Result<Self, TestkitError> {
        let files = write_tls_files(&TestCa::generate()?)?;
        let addr = launch(Some(&files.config))?;
        Ok(Self {
            addr,
            ca_pem: Some(files.ca_pem),
            _cert_dir: Some(files.dir),
        })
    }

    /// Address the broker listens on.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The CA clients must trust, or `None` for a plain broker.
    #[must_use]
    pub fn ca_pem(&self) -> Option<&str> {
        self.ca_pem.as_deref()
    }
}

fn write_tls_files(test_ca: &TestCa) -> Result<TlsFiles, TestkitError> {
    let dir = TempDir::new()?;
    let cert = dir.path().join("server.pem");
    let key = dir.path().join("server.key");
    write_file(&cert, test_ca.server_cert_pem())?;
    write_file(&key, test_ca.server_key_pem())?;
    let config = TlsConfig::Rustls {
        capath: None,
        certpath: cert.to_string_lossy().into_owned(),
        keypath: key.to_string_lossy().into_owned(),
    };
    Ok(TlsFiles {
        dir,
        config,
        ca_pem: test_ca.ca_pem().to_owned(),
    })
}

/// Starts the broker on a reserved port and waits until it accepts
/// connections. A port taken between the reservation and the broker's bind
/// shows up as a readiness failure, so the whole step is retried.
fn launch(tls: Option<&TlsConfig>) -> Result<SocketAddr, TestkitError> {
    repeat_with(|| attempt(tls))
        .take(ATTEMPTS)
        .find(|result| !matches!(result, Err(TestkitError::BrokerNotReady(_))))
        .unwrap_or(Err(TestkitError::BrokerNotReady(ATTEMPTS)))
}

fn attempt(tls: Option<&TlsConfig>) -> Result<SocketAddr, TestkitError> {
    let addr = reserve_addr()?;
    let handle = spawn_broker(broker_config(addr, tls));
    if wait_ready(addr, &handle) {
        Ok(addr)
    } else {
        Err(TestkitError::BrokerNotReady(ATTEMPTS))
    }
}

/// The ports this process has handed to a broker. The reservation is released before the broker
/// binds, so two brokers started at once could get the same port: the one that fails to bind would
/// find the other ready and a test would talk to the broker of another test (two clients with one
/// id end each other). A broker lives until the process exits, so a port is never released.
static CLAIMED: Mutex<Option<HashSet<u16>>> = Mutex::new(None);

fn claim(port: u16) -> bool {
    let mut claimed = CLAIMED.lock().unwrap_or_else(PoisonError::into_inner);
    claimed.get_or_insert_with(HashSet::new).insert(port)
}

fn free_addr() -> Result<SocketAddr, TestkitError> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?)
}

fn reserve_addr() -> Result<SocketAddr, TestkitError> {
    repeat_with(free_addr)
        .take(PORT_ATTEMPTS)
        .find(|addr| addr.as_ref().map_or(true, |addr| claim(addr.port())))
        .unwrap_or(Err(TestkitError::BrokerNotReady(PORT_ATTEMPTS)))
}

fn spawn_broker(config: Config) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut broker = Broker::new(config);
        drop(broker.start());
    })
}

fn wait_ready(addr: SocketAddr, handle: &JoinHandle<()>) -> bool {
    let started = Instant::now();
    while !reachable(addr) && !handle.is_finished() && started.elapsed() < READY_TIMEOUT {
        thread::sleep(READY_POLL);
    }
    // A broker that failed to bind ends its thread at once, and then `reachable` can only be
    // another process's listener on the same port. This narrows the race with other processes
    // (rumqttd binds its own listener, so no port can be handed over); it does not remove it.
    reachable(addr) && !handle.is_finished()
}

fn reachable(addr: SocketAddr) -> bool {
    TcpStream::connect_timeout(&addr, READY_POLL).is_ok()
}

fn broker_config(addr: SocketAddr, tls: Option<&TlsConfig>) -> Config {
    Config {
        id: 0,
        router: router_settings(),
        v4: Some(HashMap::from([(
            "gatuno-test".to_owned(),
            server_settings(addr, tls),
        )])),
        v5: None,
        ws: None,
        cluster: None,
        console: None,
        bridge: None,
        prometheus: None,
        metrics: None,
    }
}

fn router_settings() -> RouterConfig {
    RouterConfig {
        max_connections: 100,
        max_outgoing_packet_count: 200,
        max_segment_size: 1_048_576,
        max_segment_count: 10,
        custom_segment: None,
        initialized_filters: None,
        shared_subscriptions_strategy: rumqttd::Strategy::default(),
    }
}

fn server_settings(addr: SocketAddr, tls: Option<&TlsConfig>) -> ServerSettings {
    ServerSettings {
        name: "gatuno-test".to_owned(),
        listen: addr,
        tls: tls.cloned(),
        next_connection_delay_ms: 0,
        connections: ConnectionSettings {
            connection_timeout_ms: 5_000,
            max_payload_size: 1_048_576,
            max_inflight_count: 100,
            auth: None,
            external_auth: None,
            dynamic_filters: false,
        },
    }
}
