//! The "prove the user" call over the real prompt gate of `gatuno-device` and the scripted port.

use std::sync::Arc;

use gatuno_app_lock::AppLock;
use gatuno_app_lock::domain::{DeviceCredential, ProofOutcome};
use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, CredentialFallback, Device, ElapsedRealtime,
    Lifecycle, NetworkKind, PromptOutcome, PromptShowing, StartValues,
};
use gatuno_testkit::{FakeBiometricPrompt, PendingPrompt, block_on};

const START: StartValues = StartValues {
    lifecycle: Lifecycle {
        state: AppState::Foreground,
        elapsed: ElapsedRealtime::from_millis(0),
    },
    network: NetworkKind::None,
    can_authenticate: CanAuthenticate::BiometricEnrolled,
};

struct Rig {
    port: Arc<FakeBiometricPrompt>,
    device: Arc<Device>,
    lock: AppLock,
}

fn rig() -> Rig {
    let port = Arc::new(FakeBiometricPrompt::new());
    let shell: Arc<dyn BiometricPrompt> = port.clone();
    let device = Arc::new(Device::with_port(shell, START));
    let lock = AppLock::build(Arc::clone(&device));
    Rig { port, device, lock }
}

/// Waits until `count` requests joined the open prompt, with no sleep.
async fn until_joined(device: &Device, count: usize) {
    let mut joiners = device.prompt_joiners();
    while joiners.current() < count {
        joiners.changed().await;
    }
}

async fn until(device: &Device, wanted: PromptShowing) {
    let mut showing = device.prompt_showing();
    while showing.current() != wanted {
        showing.changed().await;
    }
}

/// The settings page asks for a proof once the prompt of the cover shows.
async fn prove_while_showing(rig: &Rig) -> ProofOutcome {
    until(&rig.device, PromptShowing::Showing).await;
    rig.lock.prove_user(DeviceCredential::Allowed).await
}

/// The user answers the open prompt after a second request joined it.
async fn answer_once_joined(rig: &Rig, open: PendingPrompt, outcome: PromptOutcome) {
    until_joined(&rig.device, 1).await;
    open.release(outcome);
}

/// The page asks for a biometric while the cover's prompt shows, which then passes.
async fn prove_a_biometric(rig: &Rig, open: PendingPrompt) -> ProofOutcome {
    until(&rig.device, PromptShowing::Showing).await;
    let proof = rig.lock.prove_user(DeviceCredential::Denied).await;
    open.release(PromptOutcome::Success);
    proof
}

/// The caller goes away while its prompt shows.
async fn ask_and_leave(rig: &Rig) {
    tokio::select! {
        biased;
        _ = rig.lock.prove_user(DeviceCredential::Allowed) => {}
        () = until(&rig.device, PromptShowing::Showing) => {}
    }
}

#[test]
fn each_outcome_of_the_prompt_comes_back_typed() {
    let table = [
        (PromptOutcome::Success, ProofOutcome::Success),
        (PromptOutcome::Cancelled, ProofOutcome::Cancelled),
        (PromptOutcome::LockedOut, ProofOutcome::LockedOut),
        (PromptOutcome::NoScreenLock, ProofOutcome::NoScreenLock),
        (
            PromptOutcome::NoBiometricsEnrolled,
            ProofOutcome::NoBiometricsEnrolled,
        ),
        (PromptOutcome::NoSensor, ProofOutcome::NoSensor),
        (PromptOutcome::Unavailable, ProofOutcome::Unavailable),
        (PromptOutcome::Failed, ProofOutcome::Failed),
        (PromptOutcome::NoUi, ProofOutcome::NoUi),
    ];
    for (outcome, proof) in table {
        let rig = rig();
        rig.port.answer(outcome);
        let seen = block_on(rig.lock.prove_user(DeviceCredential::Allowed)).unwrap();
        assert_eq!(seen, proof);
    }
}

#[test]
fn the_port_is_told_whether_the_device_credential_is_allowed() {
    let rig = rig();
    rig.port.answer(PromptOutcome::Success);
    rig.port.answer(PromptOutcome::Success);
    block_on(async {
        let _ = rig.lock.prove_user(DeviceCredential::Allowed).await;
        let _ = rig.lock.prove_user(DeviceCredential::Denied).await;
    })
    .unwrap();
    assert_eq!(
        rig.port.calls(),
        [CredentialFallback::Allowed, CredentialFallback::Denied]
    );
}

#[test]
fn a_call_while_the_prompt_of_the_cover_shows_joins_it_and_opens_no_second_one() {
    let rig = rig();
    let open = rig.port.pending();
    let (cover, proof, ()) = block_on(async {
        tokio::join!(
            rig.device.request_prompt(CredentialFallback::Allowed),
            prove_while_showing(&rig),
            answer_once_joined(&rig, open, PromptOutcome::Cancelled),
        )
    })
    .unwrap();
    assert_eq!(cover, PromptOutcome::Cancelled);
    assert_eq!(proof, ProofOutcome::Cancelled);
    assert_eq!(rig.port.calls().len(), 1);
}

#[test]
fn a_biometric_proof_is_busy_while_the_prompt_of_the_cover_accepts_the_screen_lock() {
    let rig = rig();
    let open = rig.port.pending();
    let (cover, proof) = block_on(async {
        tokio::join!(
            rig.device.request_prompt(CredentialFallback::Allowed),
            prove_a_biometric(&rig, open),
        )
    })
    .unwrap();
    assert_eq!(cover, PromptOutcome::Success);
    assert_eq!(proof, ProofOutcome::Busy);
    assert_eq!(rig.port.calls(), [CredentialFallback::Allowed]);
}

#[test]
fn an_abandoned_call_leaves_the_prompt_open_and_its_outcome_is_not_given_to_the_next() {
    let rig = rig();
    let open = rig.port.pending();
    rig.port.answer(PromptOutcome::Failed);
    let next = block_on(async {
        ask_and_leave(&rig).await;
        open.release(PromptOutcome::Success);
        until(&rig.device, PromptShowing::NotShowing).await;
        rig.lock.prove_user(DeviceCredential::Allowed).await
    })
    .unwrap();
    assert_eq!(next, ProofOutcome::Failed);
}
