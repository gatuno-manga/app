//! The device capability on the scripted fake port (#544).

use std::sync::Arc;
use std::time::Duration;

use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, CredentialFallback, Device, ElapsedRealtime,
    Lifecycle, Network, NetworkKind, PromptOutcome, PromptShowing, StartValues,
};
use tokio::task::JoinHandle;

use gatuno_testkit::{FakeBiometricPrompt, block_on};

const ALLOWED: CredentialFallback = CredentialFallback::Allowed;

const START: StartValues = StartValues {
    lifecycle: Lifecycle {
        state: AppState::Background,
        elapsed: ElapsedRealtime::from_millis(0),
    },
    network: NetworkKind::None,
    can_authenticate: CanAuthenticate::Nothing,
};

fn ask(device: &Arc<Device>, fallback: CredentialFallback) -> JoinHandle<PromptOutcome> {
    let device = Arc::clone(device);
    tokio::spawn(async move { device.request_prompt(fallback).await })
}

async fn until_showing(device: &Device) -> PromptShowing {
    let mut watcher = device.prompt_showing();
    while watcher.current() != PromptShowing::Showing {
        watcher.changed().await;
    }
    watcher.current()
}

/// Waits until `count` requests joined the open prompt, with no sleep.
async fn until_joined(device: &Device, count: usize) {
    let mut joiners = device.prompt_joiners();
    while joiners.current() < count {
        joiners.changed().await;
    }
}

async fn ask_in_turn(device: &Device, times: usize) -> Vec<PromptOutcome> {
    let mut seen = Vec::new();
    for _ in 0..times {
        seen.push(device.request_prompt(ALLOWED).await);
    }
    seen
}

fn device_over(port: &Arc<FakeBiometricPrompt>) -> Device {
    let port: Arc<dyn BiometricPrompt> = port.clone();
    Device::with_port(port, START)
}

#[test]
fn every_outcome_the_port_returns_comes_back_through_the_gate() {
    let all = [
        PromptOutcome::Success,
        PromptOutcome::Cancelled,
        PromptOutcome::LockedOut,
        PromptOutcome::NoScreenLock,
        PromptOutcome::NoBiometricsEnrolled,
        PromptOutcome::NoSensor,
        PromptOutcome::Unavailable,
        PromptOutcome::Failed,
        PromptOutcome::NoUi,
    ];
    let port = Arc::new(FakeBiometricPrompt::new());
    for outcome in all {
        port.answer(outcome);
    }
    let device = device_over(&port);
    let seen = block_on(ask_in_turn(&device, all.len())).unwrap();
    assert_eq!(seen, all);
}

#[test]
fn the_input_reaches_the_port_and_showing_goes_back_for_no_ui() {
    let port = Arc::new(FakeBiometricPrompt::new());
    port.answer(PromptOutcome::NoUi);
    let device = device_over(&port);
    let (outcome, showing) = block_on(async {
        let outcome = device.request_prompt(CredentialFallback::Denied).await;
        (outcome, device.prompt_showing().current())
    })
    .unwrap();
    assert_eq!(outcome, PromptOutcome::NoUi);
    assert_eq!(showing, PromptShowing::NotShowing);
    assert_eq!(port.calls(), vec![CredentialFallback::Denied]);
}

#[test]
fn showing_holds_from_the_call_until_the_outcome_returns() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let release = port.pending();
    let device = Arc::new(device_over(&port));
    let seen = block_on(async {
        let before = device.prompt_showing().current();
        let asking = ask(&device, ALLOWED);
        let opened = until_showing(&device).await;
        let while_open = device.prompt_showing().current();
        release.release(PromptOutcome::Cancelled);
        let outcome = asking.await.unwrap();
        let after = device.prompt_showing().current();
        (before, opened, while_open, outcome, after)
    })
    .unwrap();
    assert_eq!(
        seen,
        (
            PromptShowing::NotShowing,
            PromptShowing::Showing,
            PromptShowing::Showing,
            PromptOutcome::Cancelled,
            PromptShowing::NotShowing
        )
    );
}

#[test]
fn two_concurrent_requests_share_one_prompt_and_its_outcome() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let release = port.pending();
    let device = Arc::new(device_over(&port));
    let (first, second) = block_on(async {
        let first = ask(&device, ALLOWED);
        until_showing(&device).await;
        let second = ask(&device, CredentialFallback::Denied);
        until_joined(&device, 1).await;
        release.release(PromptOutcome::Success);
        (first.await.unwrap(), second.await.unwrap())
    })
    .unwrap();
    assert_eq!(
        (first, second),
        (PromptOutcome::Success, PromptOutcome::Success)
    );
    assert_eq!(
        port.calls(),
        vec![ALLOWED],
        "one prompt, opened by the first request"
    );
}

#[test]
fn a_request_after_the_outcome_opens_a_new_prompt() {
    let port = Arc::new(FakeBiometricPrompt::new());
    port.answer(PromptOutcome::Failed);
    port.answer(PromptOutcome::Success);
    let device = device_over(&port);
    let seen = block_on(async {
        (
            device.request_prompt(ALLOWED).await,
            device.request_prompt(ALLOWED).await,
        )
    })
    .unwrap();
    assert_eq!(seen, (PromptOutcome::Failed, PromptOutcome::Success));
}

#[test]
fn a_late_subscriber_sees_the_current_value_of_each_value() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let device = device_over(&port);
    device.set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(1_500));
    device.set_network(NetworkKind::Unmetered);
    device.set_can_authenticate(CanAuthenticate::BiometricEnrolled);
    let (lifecycle, network, can, showing) = block_on(async {
        (
            device.lifecycle().current(),
            device.network().current(),
            device.can_authenticate().current(),
            device.prompt_showing().current(),
        )
    })
    .unwrap();
    assert_eq!(lifecycle.state, AppState::Foreground);
    assert_eq!(lifecycle.elapsed.as_millis(), 1_500);
    assert_eq!(network.kind, NetworkKind::Unmetered);
    assert_eq!(can, CanAuthenticate::BiometricEnrolled);
    assert_eq!(showing, PromptShowing::NotShowing);
}

#[test]
fn the_start_values_are_the_first_values() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let device = device_over(&port);
    assert_eq!(device.lifecycle().current(), START.lifecycle);
    assert_eq!(
        device.network().current(),
        Network {
            kind: NetworkKind::None,
            change: 0
        }
    );
    assert_eq!(
        device.can_authenticate().current(),
        CanAuthenticate::Nothing
    );
}

#[test]
fn a_network_change_to_the_same_kind_is_a_new_value() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let device = device_over(&port);
    let mut watcher = device.network();
    device.set_network(NetworkKind::Unmetered);
    let first = block_on(watcher.changed()).unwrap().unwrap();
    device.set_network(NetworkKind::Unmetered);
    let second = block_on(watcher.changed()).unwrap().unwrap();
    assert_eq!(first.kind, second.kind);
    assert_ne!(first, second);
}

#[test]
fn a_lifecycle_change_carries_the_time_the_shell_read() {
    let port = Arc::new(FakeBiometricPrompt::new());
    let device = device_over(&port);
    let mut watcher = device.lifecycle();
    device.set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(42));
    let seen = block_on(watcher.changed()).unwrap().unwrap();
    assert_eq!(seen.state, AppState::Foreground);
    assert_eq!(seen.elapsed.since_boot(), Duration::from_millis(42));
}
