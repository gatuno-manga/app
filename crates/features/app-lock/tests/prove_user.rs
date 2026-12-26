//! The "prove the user" call over the real prompt gate of `gatuno-device` and the scripted port.

use std::error::Error;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use gatuno_app_lock::adapters::GateProver;
use gatuno_app_lock::application::ProveUser;
use gatuno_app_lock::domain::{DeviceCredential, ProofOutcome};
use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, CredentialFallback, Device, ElapsedRealtime,
    Lifecycle, NetworkKind, PromptOutcome, PromptShowing, StartValues,
};
use gatuno_testkit::{FakeBiometricPrompt, PendingPrompt};
use tokio::time::timeout;

/// Longer than any passing test takes. A gate that never answers fails the test and does not
/// hang the run.
const LIMIT: Duration = Duration::from_secs(20);

/// Runs `test` in time.
fn block_on<T>(test: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    let timed = async { timeout(LIMIT, test).await };
    Ok(gatuno_testkit::block_on(timed)??)
}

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
    prove: ProveUser,
}

fn rig() -> Rig {
    let port = Arc::new(FakeBiometricPrompt::new());
    let shell: Arc<dyn BiometricPrompt> = port.clone();
    let device = Arc::new(Device::with_port(shell, START));
    let prove = ProveUser::new(Arc::new(GateProver::new(Arc::clone(&device))));
    Rig {
        port,
        device,
        prove,
    }
}

async fn until(device: &Device, wanted: PromptShowing) {
    let mut showing = device.prompt_showing();
    while showing.current() != wanted {
        showing.changed().await;
    }
}

/// The page asks for a proof while the cover's prompt shows, which then passes.
async fn prove_meanwhile(
    rig: &Rig,
    open: PendingPrompt,
    credential: DeviceCredential,
) -> ProofOutcome {
    until(&rig.device, PromptShowing::Showing).await;
    let proof = rig.prove.run(credential).await;
    open.release(PromptOutcome::Success);
    proof
}

async fn join<A, B>(first: impl Future<Output = A>, second: impl Future<Output = B>) -> (A, B) {
    tokio::join!(first, second)
}

/// The caller goes away while its prompt shows.
async fn ask_and_leave(rig: &Rig) {
    tokio::select! {
        biased;
        _ = rig.prove.run(DeviceCredential::Allowed) => {}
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
        let seen = block_on(rig.prove.run(DeviceCredential::Allowed)).unwrap();
        assert_eq!(seen, proof);
    }
}

#[test]
fn the_port_is_told_whether_the_device_credential_is_allowed() {
    let rig = rig();
    rig.port.answer(PromptOutcome::Success);
    rig.port.answer(PromptOutcome::Success);
    block_on(async {
        let _ = rig.prove.run(DeviceCredential::Allowed).await;
        let _ = rig.prove.run(DeviceCredential::Denied).await;
    })
    .unwrap();
    assert_eq!(
        rig.port.calls(),
        [CredentialFallback::Allowed, CredentialFallback::Denied]
    );
}

/// The success of a prompt somebody else asked for is no proof of this change, whatever the two
/// accept.
#[test]
fn a_proof_is_busy_while_the_prompt_of_the_cover_shows_and_opens_no_second_one() {
    let asked = [
        (CredentialFallback::Allowed, DeviceCredential::Allowed),
        (CredentialFallback::Allowed, DeviceCredential::Denied),
        (CredentialFallback::Denied, DeviceCredential::Allowed),
        (CredentialFallback::Denied, DeviceCredential::Denied),
    ];
    for (of_cover, of_page) in asked {
        let rig = rig();
        let open = rig.port.pending();
        let asked = join(
            rig.device.request_prompt(of_cover),
            prove_meanwhile(&rig, open, of_page),
        );
        let (cover, proof) = block_on(asked).unwrap();
        assert_eq!(cover, PromptOutcome::Success);
        assert_eq!(proof, ProofOutcome::Busy);
        assert_eq!(rig.port.calls(), [of_cover]);
    }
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
        rig.prove.run(DeviceCredential::Allowed).await
    })
    .unwrap();
    assert_eq!(next, ProofOutcome::Failed);
}
