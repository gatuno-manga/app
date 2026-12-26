//! A server that answers with the bytes a test gives it.
//!
//! It cuts them where the test says: the cases a mock server of whole responses cannot send (a
//! body that stops short, a chunked body with no end, a pause in the middle of a file).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// How often a stalled connection looks at its gate.
const TICK: Duration = Duration::from_millis(5);

/// How many ticks a stalled connection waits before it gives up: a guard against a test that
/// hangs, never reached by one that passes.
const GUARD: usize = 6000;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A pause in an answer: the connection waits at it until the test opens it.
#[derive(Debug, Default)]
pub struct Gate {
    reached: AtomicBool,
    opened: AtomicBool,
}

impl Gate {
    /// A closed gate.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Whether a connection is waiting at the gate.
    #[must_use]
    pub fn reached(&self) -> bool {
        self.reached.load(Ordering::SeqCst)
    }

    /// Lets the waiting connection, and every later one, go on.
    pub fn open(&self) {
        self.opened.store(true, Ordering::SeqCst);
    }
}

fn pass(gate: &Gate) {
    gate.reached.store(true, Ordering::SeqCst);
    (0..GUARD)
        .take_while(|_| !gate.opened.load(Ordering::SeqCst))
        .for_each(|_| thread::sleep(TICK));
}

/// One step of an answer.
#[derive(Debug, Clone)]
pub enum Step {
    /// Writes these bytes.
    Send(Vec<u8>),
    /// Waits at a gate.
    Wait(Arc<Gate>),
}

/// The head of a response with a `Content-Length`.
#[must_use]
pub fn head(length: usize, extra: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\n{extra}Content-Length: {length}\r\nConnection: close\r\n\r\n")
        .into_bytes()
}

/// A whole response: the head and `body`.
#[must_use]
pub fn whole(body: &[u8]) -> Vec<Step> {
    vec![Step::Send([head(body.len(), ""), body.to_vec()].concat())]
}

const CHUNKED: &[u8] =
    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";

/// A chunked response with no `Content-Length`, ended as it should be.
#[must_use]
pub fn chunked(body: &[u8]) -> Vec<Step> {
    let size = format!("{:x}\r\n", body.len()).into_bytes();
    vec![Step::Send(
        [CHUNKED, &size, body, b"\r\n0\r\n\r\n"].concat(),
    )]
}

/// A chunked response that is cut after `body`, before its end.
#[must_use]
pub fn chunked_cut(body: &[u8]) -> Vec<Step> {
    let size = format!("{:x}\r\n", body.len()).into_bytes();
    vec![Step::Send([CHUNKED, &size, body, b"\r\n"].concat())]
}

/// A response that declares `length` bytes and sends `body`, then closes.
#[must_use]
pub fn declared(length: usize, extra: &str, body: &[u8]) -> Vec<Step> {
    vec![Step::Send([head(length, extra), body.to_vec()].concat())]
}

/// A response that stops after `first` and goes on with `rest` when the gate opens.
#[must_use]
pub fn paused(first: &[u8], rest: &[u8], gate: &Arc<Gate>) -> Vec<Step> {
    let total = first.len().saturating_add(rest.len());
    vec![
        Step::Send([head(total, ""), first.to_vec()].concat()),
        Step::Wait(Arc::clone(gate)),
        Step::Send(rest.to_vec()),
    ]
}

/// A response with a status and no body.
#[must_use]
pub fn status(code: u16) -> Vec<Step> {
    let text = format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    vec![Step::Send(text.into_bytes())]
}

type Made = Arc<dyn Fn(&str) -> Vec<Step> + Send + Sync>;

/// What a path answers.
#[derive(Clone)]
enum Route {
    Listed(Vec<Vec<Step>>),
    Made(Made),
}

type Routes = HashMap<String, Route>;
type Hits = HashMap<String, Arc<AtomicUsize>>;

/// The server: each path has a list of answers, the first for its first request, the next for
/// the next, the last for every one after.
pub struct Raw {
    address: SocketAddr,
    routes: Arc<Mutex<Routes>>,
    hits: Arc<Mutex<Hits>>,
}

impl std::fmt::Debug for Raw {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Raw").finish_non_exhaustive()
    }
}

impl Raw {
    /// Starts the server on a random loopback port.
    ///
    /// # Panics
    /// When the port cannot be bound, which fails the test.
    #[must_use]
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port");
        let address = listener.local_addr().expect("address");
        let routes = Arc::new(Mutex::new(Routes::new()));
        let hits = Arc::new(Mutex::new(Hits::new()));
        let (shared, counted) = (Arc::clone(&routes), Arc::clone(&hits));
        thread::spawn(move || accept(&listener, &shared, &counted));
        Self {
            address,
            routes,
            hits,
        }
    }

    /// The URL of `path` on this server.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// Sets the answers of a path.
    pub fn serve(&self, path: &str, answers: Vec<Vec<Step>>) {
        locked(&self.routes).insert(path.to_owned(), Route::Listed(answers));
    }

    /// Answers a path with what `made` gives for the head of each request, in lower case.
    pub fn serve_with(&self, path: &str, made: Made) {
        locked(&self.routes).insert(path.to_owned(), Route::Made(made));
    }

    /// How many requests a path got.
    #[must_use]
    pub fn hits(&self, path: &str) -> usize {
        let counter = locked(&self.hits).get(path).cloned();
        counter.map_or(0, |count| count.load(Ordering::SeqCst))
    }
}

fn accept(listener: &TcpListener, routes: &Arc<Mutex<Routes>>, hits: &Arc<Mutex<Hits>>) {
    for stream in listener.incoming().flatten() {
        let (shared, counted) = (Arc::clone(routes), Arc::clone(hits));
        thread::spawn(move || answer(stream, &shared, &counted));
    }
}

fn head_of(stream: &mut TcpStream) -> Option<String> {
    let mut seen = Vec::new();
    let mut byte = [0_u8; 1];
    while !seen.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        seen.push(byte[0]);
    }
    Some(String::from_utf8_lossy(&seen).to_lowercase())
}

fn next_index(hits: &Mutex<Hits>, path: &str) -> usize {
    let counter = locked(hits).entry(path.to_owned()).or_default().clone();
    counter.fetch_add(1, Ordering::SeqCst)
}

fn pick((routes, hits): (&Mutex<Routes>, &Mutex<Hits>), asked: &str) -> Vec<Step> {
    let path = asked.split_whitespace().nth(1).unwrap_or_default();
    let index = next_index(hits, path);
    let route = locked(routes).get(path).cloned();
    match route {
        Some(Route::Made(made)) => made(asked),
        Some(Route::Listed(answers)) => {
            let chosen = answers.get(index).or_else(|| answers.last());
            chosen.cloned().unwrap_or_else(|| status(404))
        }
        None => status(404),
    }
}

fn play(stream: &mut TcpStream, step: &Step) -> std::io::Result<()> {
    match step {
        Step::Send(bytes) => stream.write_all(bytes).and_then(|()| stream.flush()),
        Step::Wait(gate) => {
            pass(gate);
            Ok(())
        }
    }
}

fn answer(mut stream: TcpStream, routes: &Mutex<Routes>, hits: &Mutex<Hits>) {
    let Some(asked) = head_of(&mut stream) else {
        return;
    };
    let steps = pick((routes, hits), &asked);
    steps
        .iter()
        .try_for_each(|step| play(&mut stream, step))
        .ok();
}
