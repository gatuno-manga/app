//! `UniFFI` bindings of the `gatuno-device` crate: the biometric prompt port Kotlin implements,
//! the start values, and the entries through which the shell supplies the values later.
//!
//! Only this file declares the interface. `PromptAdapter` turns it into the Rust trait of
//! `gatuno-device`, so the crates never see `UniFFI` types. A change of a supplied value is a
//! call on the [`Device`] object; the prompt itself is asked for by Rust crates only.

use std::sync::Arc;

use gatuno_device::{
    AppState, CanAuthenticate, CredentialFallback, ElapsedRealtime, Lifecycle, NetworkKind,
    PromptOutcome, StartValues,
};

use crate::gate::Gate;

/// The `device` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Device {
    inner: Arc<gatuno_device::Device>,
    _gate: Gate,
}

impl Device {
    /// Builds the object over a Rust port and start values.
    pub(crate) fn over(
        gate: Gate,
        port: Arc<dyn gatuno_device::BiometricPrompt>,
        start: StartValues,
    ) -> Self {
        Self {
            inner: Arc::new(gatuno_device::Device::build(port, start)),
            _gate: gate,
        }
    }

    /// The crate's object, for the app crate's wiring.
    pub(crate) fn inner(&self) -> Arc<gatuno_device::Device> {
        Arc::clone(&self.inner)
    }

    /// The Rust port over the interface the shell handed over.
    pub(crate) fn port(inner: Arc<dyn BiometricPrompt>) -> Arc<dyn gatuno_device::BiometricPrompt> {
        Arc::new(PromptAdapter(inner))
    }
}

#[uniffi::export]
impl Device {
    /// The app moved to the foreground or background; `elapsed` is the elapsed realtime read then.
    pub fn set_lifecycle(&self, state: AppState, elapsed: ElapsedRealtime) {
        self.inner.set_lifecycle(state, elapsed);
    }

    /// The network changed. Every call is a new value, also when the kind repeats.
    pub fn set_network(&self, kind: NetworkKind) {
        self.inner.set_network(kind);
    }

    /// What the device can authenticate with; the shell calls it on every resume.
    pub fn set_can_authenticate(&self, value: CanAuthenticate) {
        self.inner.set_can_authenticate(value);
    }
}

// The probes live in their own block because the feature gate applies to the whole
// `#[uniffi::export]` impl. Kotlin only supplies the values and has no reader of them, so an
// instrumented test needs these to check what the shell supplied (#652).
#[cfg(feature = "test-probes")]
#[uniffi::export]
impl Device {
    /// The lifecycle value as the crates read it now.
    #[must_use]
    pub fn probe_lifecycle(&self) -> Lifecycle {
        self.inner.lifecycle().current()
    }

    /// The kind of the network as the crates read it now.
    #[must_use]
    pub fn probe_network(&self) -> NetworkKind {
        self.inner.network().current().kind
    }

    /// "Device can authenticate" as the crates read it now.
    #[must_use]
    pub fn probe_can_authenticate(&self) -> CanAuthenticate {
        self.inner.can_authenticate().current()
    }
}

/// How a prompt ended. Declared again here so `UniFFI` implements its traits for the crate's
/// type itself; the compiler checks that the list matches.
#[uniffi::remote(Enum)]
pub enum PromptOutcome {
    Success,
    Cancelled,
    LockedOut,
    NoScreenLock,
    NoBiometricsEnrolled,
    NoSensor,
    Unavailable,
    Failed,
    NoUi,
    Busy,
}

/// Whether the device credential may stand in for a biometric.
#[uniffi::remote(Enum)]
pub enum CredentialFallback {
    Allowed,
    Denied,
}

/// Whether the app is in the foreground.
#[uniffi::remote(Enum)]
pub enum AppState {
    Foreground,
    Background,
}

/// The kind of the current network.
#[uniffi::remote(Enum)]
pub enum NetworkKind {
    None,
    Metered,
    Unmetered,
}

/// What the device can authenticate with.
#[uniffi::remote(Enum)]
pub enum CanAuthenticate {
    Nothing,
    DeviceCredentialOnly,
    BiometricEnrolled,
}

/// The app lifecycle and the elapsed realtime of its last change.
#[uniffi::remote(Record)]
pub struct Lifecycle {
    pub state: AppState,
    pub elapsed: ElapsedRealtime,
}

/// The values the shell supplies at start.
#[uniffi::remote(Record)]
pub struct StartValues {
    pub lifecycle: Lifecycle,
    pub network: NetworkKind,
    pub can_authenticate: CanAuthenticate,
}

/// The shell could not run the prompt call at all. An exception the Kotlin side did not map is
/// this, and reads as "failed", never as a success.
#[derive(Debug, Clone, Copy, thiserror::Error, uniffi::Error)]
pub enum PromptFailure {
    /// The call threw.
    #[error("prompt call failed")]
    Failed,
}

impl From<uniffi::UnexpectedUniFFICallbackError> for PromptFailure {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed
    }
}

/// The biometric prompt the shell implements over `BiometricPrompt`. It keeps no Activity: it
/// asks the shell's holder at call time and answers "no UI" when none is resumed.
#[uniffi::export(with_foreign)]
#[async_trait::async_trait]
pub trait BiometricPrompt: Send + Sync + std::fmt::Debug {
    /// Shows the prompt; `fallback` lets the screen lock stand in.
    async fn prompt(&self, fallback: CredentialFallback) -> Result<PromptOutcome, PromptFailure>;
}

/// The Rust trait over the interface Kotlin implements.
#[derive(Debug)]
struct PromptAdapter(Arc<dyn BiometricPrompt>);

#[async_trait::async_trait]
impl gatuno_device::BiometricPrompt for PromptAdapter {
    async fn prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        self.0
            .prompt(fallback)
            .await
            .unwrap_or(PromptOutcome::Failed)
    }
}

/// A port with no Activity, so no prompt.
#[cfg(test)]
#[derive(Debug)]
struct NoUi;

#[cfg(test)]
#[async_trait::async_trait]
impl gatuno_device::BiometricPrompt for NoUi {
    async fn prompt(&self, _: CredentialFallback) -> PromptOutcome {
        PromptOutcome::NoUi
    }
}

#[cfg(test)]
#[derive(Debug)]
struct Scripted(Result<PromptOutcome, PromptFailure>);

#[cfg(test)]
#[async_trait::async_trait]
impl BiometricPrompt for Scripted {
    async fn prompt(&self, _: CredentialFallback) -> Result<PromptOutcome, PromptFailure> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use std::future::Future;

    fn block_on<T>(future: impl Future<Output = T>) -> Result<T, std::io::Error> {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .map(|runtime| runtime.block_on(future))
    }

    use super::*;

    fn device() -> Device {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        Device::over(
            Gate::new(runtime.handle().clone()),
            Arc::new(NoUi),
            StartValues {
                lifecycle: Lifecycle {
                    state: AppState::Background,
                    elapsed: ElapsedRealtime::from_millis(0),
                },
                network: NetworkKind::None,
                can_authenticate: CanAuthenticate::Nothing,
            },
        )
    }

    fn outcome_of(answer: Result<PromptOutcome, PromptFailure>) -> PromptOutcome {
        let port = Device::port(Arc::new(Scripted(answer)));
        block_on(port.prompt(CredentialFallback::Allowed)).unwrap()
    }

    #[test]
    fn the_adapter_passes_an_outcome_through() {
        assert_eq!(
            outcome_of(Ok(PromptOutcome::LockedOut)),
            PromptOutcome::LockedOut
        );
    }

    #[test]
    fn a_throwing_shell_reads_as_failed_never_as_success() {
        assert_eq!(
            outcome_of(Err(PromptFailure::Failed)),
            PromptOutcome::Failed
        );
    }

    #[test]
    fn the_shell_entries_reach_the_values() {
        let device = device();
        device.set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(9));
        device.set_network(NetworkKind::Metered);
        device.set_can_authenticate(CanAuthenticate::DeviceCredentialOnly);
        assert_eq!(device.inner.lifecycle().current().elapsed.as_millis(), 9);
        assert_eq!(device.inner.network().current().kind, NetworkKind::Metered);
        assert_eq!(
            device.inner.can_authenticate().current(),
            CanAuthenticate::DeviceCredentialOnly
        );
    }
}
