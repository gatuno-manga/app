//! The order, the bounds and the results of the sign-out sequence, over a recording stand-in
//! for each port (#555). The real crates are in `sign_out.rs`.

#![cfg(test)]

use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_app::sign_out::{
    Boxed, Cancels, LOGOUT_LIMIT, LogoutPort, PendingPort, Ports, RealtimePort, Sequence,
    SessionPort, SignOutResult, StepFailed, Stop, TEARDOWN_LIMIT, Taken, Wipes,
};
use gatuno_core::ServerOrigin;
use gatuno_session::{Credentials, SecretStoreError, Token};
use gatuno_testkit::block_on_paused;
use tokio::time::{Instant, timeout};

type Journal = Arc<Mutex<Vec<String>>>;

fn note(journal: &Journal, line: &str) {
    journal
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(line.to_owned());
}

fn lines(journal: &Journal) -> Vec<String> {
    journal
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// What a stand-in does when it is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Works,
    Fails,
    Hangs,
}

#[derive(Debug, Clone)]
struct Plan {
    detached: Mode,
    again: Mode,
    set: Mode,
    realtime: Mode,
    cancel: Mode,
    profile: Mode,
    lists: Mode,
    logout: Mode,
    /// `Works` when the session holds tokens.
    held: Mode,
}

impl Plan {
    const fn ok() -> Self {
        Self {
            detached: Mode::Works,
            again: Mode::Works,
            set: Mode::Works,
            realtime: Mode::Works,
            cancel: Mode::Works,
            profile: Mode::Works,
            lists: Mode::Works,
            logout: Mode::Works,
            held: Mode::Works,
        }
    }
}

#[derive(Debug)]
struct Fake {
    journal: Journal,
    plan: Plan,
    marked: AtomicBool,
}

fn credentials() -> Credentials {
    let origin = ServerOrigin::new("https://gatuno.example").unwrap();
    Credentials::new(origin, Token::new("access"), Token::new("refresh"))
}

fn store_result(mode: Mode) -> Result<(), SecretStoreError> {
    matches!(mode, Mode::Works)
        .then_some(())
        .ok_or(SecretStoreError::Transient)
}

fn step_result(mode: Mode) -> Result<(), StepFailed> {
    matches!(mode, Mode::Works).then_some(()).ok_or(StepFailed)
}

async fn behave(mode: Mode) -> Result<(), StepFailed> {
    match mode {
        Mode::Hangs => pending().await,
        other => step_result(other),
    }
}

impl Fake {
    fn record(&self, line: &str) {
        note(&self.journal, line);
    }

    async fn realtime_call(&self) {
        self.record("disconnect");
        behave(self.plan.realtime).await.ok();
    }

    async fn wipe_call(&self, name: &str, mode: Mode) -> Result<(), StepFailed> {
        self.record(&format!("wipe {name}"));
        behave(mode).await
    }

    async fn logout_call(&self) -> Result<(), StepFailed> {
        self.record("logout");
        behave(self.plan.logout).await
    }
}

impl SessionPort for Fake {
    fn detach(&self) -> Taken {
        self.record("detach");
        Taken {
            credentials: step_result(self.plan.held).ok().map(|()| credentials()),
            cleared: store_result(self.plan.detached),
        }
    }

    fn clear_again(&self) -> Result<(), SecretStoreError> {
        self.record("clear again");
        store_result(self.plan.again)
    }
}

impl PendingPort for Fake {
    fn set(&self) -> Result<(), StepFailed> {
        self.record("set pending");
        let done = step_result(self.plan.set);
        self.marked.store(done.is_ok(), Ordering::SeqCst);
        done
    }

    fn reset(&self) -> Result<(), StepFailed> {
        self.record("reset pending");
        self.marked.store(false, Ordering::SeqCst);
        Ok(())
    }
}

async fn cancel(journal: Journal, mode: Mode) {
    note(&journal, "cancel");
    behave(mode).await.ok();
}

fn stop(journal: Journal, mode: Mode) -> Stop {
    Box::new(move || Box::pin(cancel(journal, mode)))
}

impl Cancels for Fake {
    fn capture(&self) -> Stop {
        self.record("capture");
        stop(Arc::clone(&self.journal), self.plan.cancel)
    }
}

impl RealtimePort for Fake {
    fn disconnect(&self) -> Boxed<'_, ()> {
        Box::pin(self.realtime_call())
    }
}

#[derive(Debug)]
struct Named(Arc<Fake>, &'static str, Mode);

impl Wipes for Named {
    fn name(&self) -> &'static str {
        self.1
    }

    fn wipe(&self) -> Boxed<'_, Result<(), StepFailed>> {
        Box::pin(self.0.wipe_call(self.1, self.2))
    }
}

impl LogoutPort for Fake {
    fn logout(&self, _credentials: Credentials) -> Boxed<'_, Result<(), StepFailed>> {
        Box::pin(self.logout_call())
    }
}

fn world(plan: Plan) -> (Arc<Fake>, Journal, Sequence) {
    let journal = Journal::default();
    let (profile, lists) = (plan.profile, plan.lists);
    let fake = Arc::new(Fake {
        journal: Arc::clone(&journal),
        plan,
        marked: AtomicBool::new(false),
    });
    let session: Arc<dyn SessionPort> = fake.clone();
    let pending: Arc<dyn PendingPort> = fake.clone();
    let cancels: Arc<dyn Cancels> = fake.clone();
    let realtime: Arc<dyn RealtimePort> = fake.clone();
    let logout: Arc<dyn LogoutPort> = fake.clone();
    let ports = Ports {
        session,
        pending,
        cancels: vec![cancels],
        realtime,
        profile: Arc::new(Named(Arc::clone(&fake), "profile", profile)),
        lists: Arc::new(Named(Arc::clone(&fake), "lists", lists)),
        logout,
    };
    (fake, journal, Sequence::new(ports))
}

fn position(seen: &[String], line: &str) -> usize {
    seen.iter()
        .position(|each| each == line)
        .unwrap_or_else(|| panic!("`{line}` was not called: {seen:?}"))
}

#[test]
fn the_scopes_are_captured_then_the_bump_then_the_cancels_then_the_wipes_then_logout() {
    let (_fake, journal, sequence) = world(Plan::ok());
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::Cleared);
    let seen = lines(&journal);
    assert_eq!(seen.first().map(String::as_str), Some("capture"));
    assert_eq!(seen.get(1).map(String::as_str), Some("detach"));
    let after = |line| position(&seen, line);
    let teardown = ["disconnect", "cancel", "wipe profile", "wipe lists"];
    assert!(teardown.iter().all(|line| after(line) > after("detach")));
    assert!(after("cancel") < after("wipe profile"));
    assert!(after("wipe lists") < after("logout"));
    assert_eq!(seen.last().map(String::as_str), Some("logout"));
}

#[test]
fn a_failed_clear_is_tried_again_then_marked_and_steps_3_and_4_still_run() {
    let plan = Plan {
        detached: Mode::Fails,
        again: Mode::Fails,
        ..Plan::ok()
    };
    let (fake, journal, sequence) = world(plan);
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::MarkedPending);
    assert!(fake.marked.load(Ordering::SeqCst));
    let seen = lines(&journal);
    let after = |line| position(&seen, line);
    assert!(after("clear again") < after("set pending"));
    assert!(after("set pending") < after("disconnect"));
    assert!(after("wipe lists") < after("logout"));
}

#[test]
fn a_second_try_that_works_is_cleared() {
    let plan = Plan {
        detached: Mode::Fails,
        ..Plan::ok()
    };
    let (_fake, journal, sequence) = world(plan);
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::Cleared);
    assert!(!lines(&journal).contains(&"set pending".to_owned()));
}

#[test]
fn a_field_that_cannot_be_set_is_may_remain_and_the_teardown_and_logout_still_run() {
    let plan = Plan {
        detached: Mode::Fails,
        again: Mode::Fails,
        set: Mode::Fails,
        ..Plan::ok()
    };
    let (_fake, journal, sequence) = world(plan);
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::MayRemain);
    assert!(lines(&journal).contains(&"logout".to_owned()));
}

#[test]
fn a_session_that_held_no_tokens_sends_no_logout_and_still_clears_and_tears_down() {
    let plan = Plan {
        held: Mode::Fails,
        ..Plan::ok()
    };
    let (_fake, journal, sequence) = world(plan);
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::Cleared);
    let seen = lines(&journal);
    assert!(seen.contains(&"disconnect".to_owned()));
    assert!(!seen.contains(&"logout".to_owned()));
}

/// Runs the sequence and says how long it took.
async fn timed(sequence: &Sequence) -> (SignOutResult, Duration) {
    let started = Instant::now();
    let result = sequence.run().await;
    (result, started.elapsed())
}

#[test]
fn a_teardown_that_hangs_still_reaches_logout_within_the_bounds() {
    let plan = Plan {
        realtime: Mode::Hangs,
        cancel: Mode::Hangs,
        profile: Mode::Hangs,
        lists: Mode::Hangs,
        ..Plan::ok()
    };
    let (_fake, journal, sequence) = world(plan);
    let (result, took) = block_on_paused(timed(&sequence)).unwrap();
    assert_eq!(result, SignOutResult::Cleared);
    // The four calls wait at the same time: one bound, not four.
    assert!(took >= TEARDOWN_LIMIT && took < LOGOUT_LIMIT);
    let seen = lines(&journal);
    assert!(position(&seen, "detach") < position(&seen, "disconnect"));
    assert!(position(&seen, "disconnect") < position(&seen, "logout"));
}

#[test]
fn a_logout_that_hangs_is_dropped_after_its_bound() {
    let plan = Plan {
        logout: Mode::Hangs,
        ..Plan::ok()
    };
    let (_fake, _journal, sequence) = world(plan);
    let (_, took) = block_on_paused(timed(&sequence)).unwrap();
    assert!(took >= LOGOUT_LIMIT && took < LOGOUT_LIMIT + Duration::from_millis(100));
}

#[test]
fn a_failed_logout_changes_nothing_locally() {
    let plan = Plan {
        logout: Mode::Fails,
        ..Plan::ok()
    };
    let (_fake, _journal, sequence) = world(plan);
    let result = block_on_paused(sequence.run()).unwrap();
    assert_eq!(result, SignOutResult::Cleared);
}

async fn both(sequence: Arc<Sequence>) -> (SignOutResult, SignOutResult) {
    let second = Arc::clone(&sequence);
    let other = tokio::spawn(run_of(second));
    let first = sequence.run().await;
    (first, other.await.unwrap())
}

async fn run_of(sequence: Arc<Sequence>) -> SignOutResult {
    sequence.run().await
}

#[test]
fn two_runs_at_once_do_not_interleave() {
    let (_fake, journal, sequence) = world(Plan::ok());
    let results = block_on_paused(both(Arc::new(sequence))).unwrap();
    assert_eq!(results, (SignOutResult::Cleared, SignOutResult::Cleared));
    let run = [
        "capture",
        "detach",
        "disconnect",
        "cancel",
        "wipe profile",
        "wipe lists",
        "logout",
    ];
    let twice: Vec<&str> = run.iter().chain(run.iter()).copied().collect();
    assert_eq!(lines(&journal), twice);
}

/// The setting of `plan` that `name` is.
fn slot<'plan>(plan: &'plan mut Plan, name: &str) -> &'plan mut Mode {
    match name {
        "disconnect" => &mut plan.realtime,
        "cancel" => &mut plan.cancel,
        "profile" => &mut plan.profile,
        _ => &mut plan.logout,
    }
}

/// The plan whose `name` call hangs, and the line that call records.
fn hanging(name: &'static str) -> (Plan, &'static str) {
    let mut plan = Plan::ok();
    *slot(&mut plan, name) = Mode::Hangs;
    let line = if name == "profile" {
        "wipe profile"
    } else {
        name
    };
    (plan, line)
}

async fn stopped(sequence: &Sequence) -> bool {
    timeout(Duration::from_millis(1), sequence.run())
        .await
        .is_err()
}

#[test]
fn a_run_stopped_at_any_step_has_taken_the_tokens_out_before_the_teardown() {
    // Stopping the future where a call hangs is the injected stop.
    for name in ["disconnect", "cancel", "profile", "logout"] {
        let (plan, line) = hanging(name);
        let (_fake, journal, sequence) = world(plan);
        assert!(block_on_paused(stopped(&sequence)).unwrap(), "{name}");
        let seen = lines(&journal);
        assert!(position(&seen, "detach") < position(&seen, line), "{name}");
    }
}

#[test]
fn a_saved_sign_in_resets_the_field_only_when_this_process_set_it() {
    let plan = Plan {
        detached: Mode::Fails,
        again: Mode::Fails,
        ..Plan::ok()
    };
    let (fake, journal, sequence) = world(plan);
    let resets = || {
        lines(&journal)
            .iter()
            .filter(|line| *line == "reset pending")
            .count()
    };
    sequence.signed_in();
    assert_eq!(resets(), 0);
    block_on_paused(sequence.run()).unwrap();
    assert!(fake.marked.load(Ordering::SeqCst));
    sequence.signed_in();
    assert!(!fake.marked.load(Ordering::SeqCst));
    assert_eq!(resets(), 1);
    sequence.signed_in();
    assert_eq!(resets(), 1);
}
