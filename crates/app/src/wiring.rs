//! Lifecycle and network wiring (#588). Exports nothing over ffi.
//!
//! `gatuno-session`, `gatuno-http` and `gatuno-images` cannot depend on `gatuno-device`, so their
//! lifecycle entries have no caller below the app tier. This module is that caller. It watches
//! the lifecycle and network values of `device` and the reachability of `http`, and calls six
//! entries. The order of the calls and the debounce live here and nowhere else; the stable
//! period of reachability stays in `http`.
//!
//! - Background: `Session::pause_refresh`.
//! - Foreground: `Http::resumed` first, `Session::resume_refresh` second.
//! - A network change: `Http::network_changed`, once for a burst, [`NETWORK_DEBOUNCE`] after
//!   the last change of it. `Images::network_changed` second, unless the device is left with no
//!   network.
//! - Reachable, the first value included: `Session::server_reachable_again`. Unreachable calls
//!   nothing.
//!
//! The current values apply at start: a process that starts in the background pauses the
//! session once. A start in the foreground and the network value at start call nothing, since
//! both are the state the entries already assume and `http` probes at its own start. Every
//! wake-up to foreground calls the foreground entries, also when the state repeats, because
//! the watch can merge a background and a foreground into one foreground.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use gatuno_device::{AppState, Device, Lifecycle, Network, NetworkKind, Watch as DeviceWatch};
use gatuno_http::{Http, Reachability, Watch as HttpWatch};
use gatuno_images::Images;
use gatuno_session::Session;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Network changes less than this apart give one call of the "network changed" entry, made
/// this long after the last of them (`SYNC-O3`).
pub const NETWORK_DEBOUNCE: Duration = Duration::from_secs(1);

/// The running wiring. Dropping it stops the three tasks.
#[derive(Debug)]
pub struct Wiring {
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Wiring {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
    }
}

/// The objects whose entries the wiring calls.
#[derive(Debug, Clone)]
pub struct Entries {
    session: Arc<Session>,
    http: Arc<Http>,
    images: Arc<Images>,
}

impl Entries {
    /// Groups the session, the client and the images the wiring calls.
    #[must_use]
    pub const fn new(session: Arc<Session>, http: Arc<Http>, images: Arc<Images>) -> Self {
        Self {
            session,
            http,
            images,
        }
    }

    fn pause(&self) {
        call("session pause", &*self.session, Session::pause_refresh);
    }

    /// The client first, the session second.
    fn resume(&self) {
        call("http resumed", &*self.http, Http::resumed);
        call("session resume", &*self.session, Session::resume_refresh);
    }

    fn network_changed(&self) {
        call("http network changed", &*self.http, Http::network_changed);
    }

    fn on_another_network(&self) {
        let images = &*self.images;
        call("images network changed", images, Images::network_changed);
    }

    fn reachable_again(&self) {
        call(
            "session server reachable again",
            &*self.session,
            Session::server_reachable_again,
        );
    }
}

/// Starts the wiring on `runtime`. The three watches are read here, so the values current at
/// this call are the ones applied first and no change after it is missed.
#[must_use]
pub fn start(runtime: &Handle, device: &Device, entries: &Entries) -> Wiring {
    let reachability = entries.http.reachability();
    let tasks = vec![
        runtime.spawn(lifecycle(device.lifecycle(), entries.clone())),
        runtime.spawn(network(device.network(), entries.clone())),
        runtime.spawn(reachable(reachability, entries.clone())),
    ];
    Wiring { tasks }
}

/// Runs one entry. An entry that panics is logged and the wiring goes on.
fn call<T>(entry: &'static str, target: &T, run: fn(&T)) {
    if catch_unwind(AssertUnwindSafe(|| run(target))).is_err() {
        failed(entry);
    }
}

fn failed(entry: &'static str) {
    tracing::error!(entry, "a wiring entry failed");
}

/// Lifecycle changes are handled one at a time, in the order they arrived: this one task
/// finishes both calls of a foreground before it reads the next value. The watch keeps only the
/// newest value, so a background and a foreground that follow each other at once (a freeze, Doze)
/// can reach this task as one foreground. For that reason every wake-up to foreground calls
/// both entries, also when the state is the one applied last: they are safe to repeat.
/// Background pauses only on a real transition (pausing twice is safe too, but there is
/// nothing to gain).
async fn lifecycle(mut watch: DeviceWatch<Lifecycle>, entries: Entries) {
    let mut applied = watch.current().state;
    if applied == AppState::Background {
        entries.pause();
    }
    while let Some(value) = watch.changed().await {
        applied = step(applied, value.state, &entries);
    }
}

/// Applies `next`; returns the state now applied.
fn step(applied: AppState, next: AppState, entries: &Entries) -> AppState {
    match (applied, next) {
        (AppState::Foreground, AppState::Background) => entries.pause(),
        (_, AppState::Foreground) => entries.resume(),
        (AppState::Background, AppState::Background) => {}
    }
    next
}

/// Waits until [`NETWORK_DEBOUNCE`] passes with no change. `None` when the device is gone.
async fn quiet(watch: &mut DeviceWatch<Network>) -> Option<()> {
    while let Ok(next) = timeout(NETWORK_DEBOUNCE, watch.changed()).await {
        next?;
    }
    Some(())
}

/// The client first, so that its probe of the new network is due when the images look at it.
/// With no network there is nothing to ask for.
fn moved(entries: &Entries, kind: NetworkKind) {
    entries.network_changed();
    if kind != NetworkKind::None {
        entries.on_another_network();
    }
}

/// A burst of network changes gives one call, [`NETWORK_DEBOUNCE`] after the last of them.
async fn network(mut watch: DeviceWatch<Network>, entries: Entries) {
    while watch.changed().await.is_some() && quiet(&mut watch).await.is_some() {
        moved(&entries, watch.current().kind);
    }
}

/// Each change to reachable, the first value included, tells the session; `http` already
/// holds the stable period, so there is no delay here.
async fn reachable(mut watch: HttpWatch<Reachability>, entries: Entries) {
    tell(watch.current(), &entries);
    while let Some(value) = watch.changed().await {
        tell(value, &entries);
    }
}

fn tell(value: Reachability, entries: &Entries) {
    if value == Reachability::Reachable {
        entries.reachable_again();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::call;

    #[test]
    fn a_panicking_entry_is_caught_and_the_next_one_runs() {
        let ran = AtomicBool::new(false);
        call("first", &(), |()| std::panic::panic_any("boom"));
        call("second", &ran, |flag| flag.store(true, Ordering::SeqCst));
        assert!(ran.load(Ordering::SeqCst));
    }
}
