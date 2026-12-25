//! `UniFFI` bindings of the `gatuno-settings` crate.
//!
//! Records, objects and error mapping go here and in no other file. The page of the download rules
//! (#467): [`Settings::open_download_rules`] builds a [`DownloadRulesScreen`], which takes no input
//! and is ready at once unless the settings file could not be read. A choice shows at once; one
//! that is not saved is taken back, and [`DownloadRulesState::failed_saves`] grows, which is when
//! the page says so (`SET-C8`). Nothing here asks who is signed in or whether the server answers.

use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_preferences::{BookType as DownloadRuleType, DownloadNetwork};
use gatuno_settings::application::{DownloadRulesScreen as Page, StateWatch};
use gatuno_settings::domain as model;
use tokio::runtime::Handle;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `settings` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Settings {
    inner: gatuno_settings::Settings,
    gate: Gate,
}

impl Feature for Settings {
    /// Over `preferences`, and the runtime the writes run on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_settings::Wiring {
            preferences: over.domains.preferences.shared_settings(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_settings::Settings::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Settings {
    /// The page of the download rules. It takes no input and returns at once; the caller closes it
    /// when the page leaves the back stack. A guest can open it (`SET-R2`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_download_rules(&self) -> Result<Arc<DownloadRulesScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(DownloadRulesScreen {
            page: self.inner.open_download_rules(),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the download rules. Closing it ends its watches; a choice already made is
/// still stored.
#[derive(Debug, uniffi::Object)]
pub struct DownloadRulesScreen {
    page: Page,
    gate: Gate,
}

#[uniffi::export]
impl DownloadRulesScreen {
    /// The state now, so the page has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<DownloadRulesState, ErrorCode> {
        self.gate.enter()?;
        Ok(self.page.state().into())
    }

    /// Tells `listener` the state now and then each change, until the subscription is cancelled
    /// (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn DownloadRulesStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.page.watch();
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Lets books of `book_type` download over `network`. Every open page shows it at once, and it
    /// is stored in the background. It is ignored while the saved rules are not known.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn choose(
        &self,
        book_type: DownloadRuleType,
        network: DownloadNetwork,
    ) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.page.choose(book_type, network);
        Ok(())
    }
}

/// The book types that have a download rule, `BookType` in the crate. Declared again here so
/// `UniFFI` implements its traits for the crate's type itself.
#[uniffi::remote(Enum)]
pub enum DownloadRuleType {
    Manga,
    Manhwa,
    Manhua,
    Book,
    Other,
}

/// The networks a download may use.
#[uniffi::remote(Enum)]
pub enum DownloadNetwork {
    WifiOnly,
    WifiAndMobile,
}

/// Whether the saved rules are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadRulesPhase {
    /// They are not: the rules are the defaults and the page takes no choice.
    Loading,
    /// They are.
    Ready,
}

impl From<model::Phase> for DownloadRulesPhase {
    fn from(phase: model::Phase) -> Self {
        match phase {
            model::Phase::Loading => Self::Loading,
            model::Phase::Ready => Self::Ready,
        }
    }
}

/// The rule of one book type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DownloadRule {
    /// The book type; `Other` includes books with no type.
    pub book_type: DownloadRuleType,
    /// The networks its downloads may use.
    pub network: DownloadNetwork,
}

/// The state of the page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadRulesState {
    /// Whether the saved rules are known.
    pub phase: DownloadRulesPhase,
    /// One rule for each book type, in the order the page shows them.
    pub rules: Vec<DownloadRule>,
    /// How many choices of this page could not be saved and were taken back. The page says so when
    /// it grows.
    pub failed_saves: u32,
}

impl From<model::State> for DownloadRulesState {
    fn from(state: model::State) -> Self {
        let model::Shown { phase, rules } = state.shown;
        let rule = |book_type| DownloadRule {
            book_type,
            network: rules.get(book_type),
        };
        Self {
            phase: phase.into(),
            rules: DownloadRuleType::ALL.into_iter().map(rule).collect(),
            failed_saves: state.failed_saves,
        }
    }
}

/// Who is told the state of the page. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait DownloadRulesStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: DownloadRulesState) -> Result<(), ListenerFailure>;
    /// The page is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn DownloadRulesStateListener>);

impl Listener for StateSink {
    type Value = DownloadRulesState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl Watched for StateWatch {
    type Value = DownloadRulesState;

    fn current(&self) -> DownloadRulesState {
        Self::current(self).into()
    }

    async fn changed(&mut self) -> Option<DownloadRulesState> {
        Self::changed(self).await.map(Into::into)
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
