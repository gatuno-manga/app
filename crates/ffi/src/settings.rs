//! `UniFFI` bindings of the `gatuno-settings` crate.
//!
//! Records, objects and error mapping go here and in no other file: the settings hub, the page of
//! the download rules and, at the end, the diagnostics of the about page (#425).
//!
//! The settings hub (#421): [`Settings::open_hub`] builds a [`SettingsHubScreen`], which takes no
//! input. The hub (#575) and its Appearance and Reading pages (#576) each open one; they show
//! the same values and share one queue of writes. The state has a stream, is whole at the first
//! read and never waits for the server (`SET-O1`): there is no loading and no failed state.
//!
//! What the screens read from the state (the frames of #419):
//!
//! - `card` is the profile card; it opens the profile, or sign-in for a guest (`SET-C9`);
//! - `entries` are the rows that open a page and show now, in the order of the list. The groups,
//!   the texts and the destination of each are Kotlin's. The certificates page has no entry
//!   until #434 decides whether it stays (`SET-C13`);
//! - `server_host` is the description of the server row;
//! - the sensitive-content switch is a row that is always there, so it is no entry.
//!
//! Every `set_...` command is a suspend function that answers when the value is stored. The
//! state changes then and not before, so a write that throws [`SettingsWriteError`] leaves the
//! previous value selected and the screen only says so (`SET-G3`). Commands apply in the order
//! they were called and one that was called is carried out, also when its caller is cancelled.
//!
//! The state holds the name and the email. `Debug` here leaves them out; the `toString()` of the
//! generated Kotlin data class does not, so Kotlin never logs a state.
//!
//! The page of the download rules (#467): [`Settings::open_download_rules`] builds a
//! [`DownloadRulesScreen`], which takes no input and is ready at once unless the settings file could not be read. A choice shows at once; one
//! that is not saved is taken back, and [`DownloadRulesState::failed_saves`] grows, which is when
//! the page says so (`SET-C8`). Nothing of it asks who is signed in or whether the server answers.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_preferences::{
    BookType as DownloadRuleType, DownloadNetwork, DyslexiaPreset, FontFamily as ReaderFontFamily,
    Italics, ReaderNumber, ReaderTheme, ReadingRuler, SensitiveContent, StepDirection,
    TextAlignment as ReaderTextAlignment, Theme as AppTheme,
};
use gatuno_settings::Screen;
use gatuno_settings::adapters::LoggerFiles;
use gatuno_settings::application::{Diagnostics, DownloadRulesScreen as RulesPage, RulesWatch};
use gatuno_settings::domain::{self as model, Change, WriteError};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::preferences::ReaderValues;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `settings` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Settings {
    inner: gatuno_settings::Settings,
    diagnostics: Diagnostics,
    gate: Gate,
}

impl Feature for Settings {
    /// Over `preferences`, `account`, the session, the device, the client, the logger and
    /// the runtime its screens work on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_settings::Wiring {
            preferences: over.domains.preferences.shared_settings(),
            account: over.domains.account.inner(),
            session: over.capabilities.session.inner(),
            device: over.capabilities.device.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        let logs = LoggerFiles::new(over.capabilities.logging.installed());
        Self {
            inner: gatuno_settings::Settings::build(wiring),
            diagnostics: Diagnostics::new(Arc::new(logs)),
            gate,
        }
    }
}

#[uniffi::export]
impl Settings {
    /// A screen over the settings, for the hub or one of its pages. It returns at once with the
    /// whole state; the caller closes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_hub(&self) -> Result<Arc<SettingsHubScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(SettingsHubScreen {
            screen: self.inner.open_hub(),
            gate: self.gate.clone(),
        }))
    }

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

    /// The diagnostics of the about page. It takes no input and reads nothing yet; the caller
    /// closes it when the page leaves the back stack. A guest can open it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_diagnostics(&self) -> Result<Arc<DiagnosticsScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(DiagnosticsScreen {
            diagnostics: self.diagnostics.clone(),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the settings hub and its pages. Kotlin gets it from [`Settings::open_hub`].
#[derive(Debug, uniffi::Object)]
pub struct SettingsHubScreen {
    screen: Screen,
    gate: Gate,
}

impl SettingsHubScreen {
    /// Queues `change` before the first await of its caller, so two quick taps are stored in
    /// their order. A refusing gate queues nothing.
    fn queue(&self, change: Change) -> impl Future<Output = Answer> + Send + 'static {
        let queued = self.gate.enter().map(|()| self.screen.write(change));
        answered(queued)
    }
}

/// What a write command answers.
type Answer = Result<(), SettingsWriteError>;

async fn answered(
    queued: Result<impl Future<Output = Result<(), WriteError>> + Send, ErrorCode>,
) -> Answer {
    Ok(queued?.await?)
}

#[uniffi::export]
impl SettingsHubScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<SettingsHubState, ErrorCode> {
        self.gate.enter()?;
        Ok(SettingsHubState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn SettingsHubStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Stores the theme of the app (`SET-C1`). The shell applies it.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous theme stays.
    pub async fn set_theme(&self, theme: AppTheme) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::Theme(theme));
        self.gate.run(queued).await
    }

    /// Stores whether sensitive content is shown (`SET-C3`).
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous choice stays.
    pub async fn set_sensitive_content(
        &self,
        choice: SensitiveContent,
    ) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::SensitiveContent(choice));
        self.gate.run(queued).await
    }

    /// Stores the reader theme (`SET-C4`), as the commands below do for the other reader values.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn set_reader_theme(&self, theme: ReaderTheme) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::ReaderTheme(theme));
        self.gate.run(queued).await
    }

    /// Stores the font family of the reader.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn set_font_family(
        &self,
        family: ReaderFontFamily,
    ) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::FontFamily(family));
        self.gate.run(queued).await
    }

    /// Stores the paragraph alignment of the reader.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn set_text_alignment(
        &self,
        alignment: ReaderTextAlignment,
    ) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::TextAlignment(alignment));
        self.gate.run(queued).await
    }

    /// Stores whether the reader draws italics.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn set_italics(&self, italics: Italics) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::Italics(italics));
        self.gate.run(queued).await
    }

    /// Stores whether the reading ruler is on.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn set_reading_ruler(&self, ruler: ReadingRuler) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::ReadingRuler(ruler));
        self.gate.run(queued).await
    }

    /// Turns the dyslexia preset on or off.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous values stay.
    pub async fn set_dyslexia_preset(
        &self,
        preset: DyslexiaPreset,
    ) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::DyslexiaPreset(preset));
        self.gate.run(queued).await
    }

    /// Moves one number of the reader by one step. A step at a limit changes nothing and
    /// succeeds.
    ///
    /// # Errors
    ///
    /// [`SettingsWriteError`]; the previous value stays.
    pub async fn step_reader_number(
        &self,
        number: ReaderNumber,
        direction: StepDirection,
    ) -> Result<(), SettingsWriteError> {
        let queued = self.queue(Change::Step(number, direction));
        self.gate.run(queued).await
    }

    /// Ends what the screen follows. A write that was called is still carried out. Not named
    /// `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

/// Why a setting was not stored. The previous value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum SettingsWriteError {
    /// The value could not be written.
    #[error("the setting was not written")]
    NotWritten,
    /// The settings file cannot be read, so it was not replaced. The next write tries again.
    #[error("the settings file is unreadable")]
    Unreadable,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for SettingsWriteError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<WriteError> for SettingsWriteError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::NotWritten => Self::NotWritten,
            WriteError::Unreadable => Self::Unreadable,
            WriteError::Stopped => ErrorCode::Transient.into(),
        }
    }
}

/// Whether sensitive content is shown. Declared again here so `UniFFI` implements its traits for
/// the type of `gatuno-preferences` itself; the compiler checks that the list matches.
#[uniffi::remote(Enum)]
pub enum SensitiveContent {
    Hidden,
    Shown,
}

/// The profile card (`SET-C9`).
#[derive(Clone, PartialEq, Eq, uniffi::Enum)]
pub enum SettingsCard {
    /// Nobody is signed in: the card opens sign-in.
    Guest,
    /// Signed in, with nothing known of the user yet, as after a first start offline: a neutral
    /// label. The profile replaces it when it comes.
    Unnamed,
    /// The last profile known of the user.
    Known {
        /// The display name (`USER-C2`).
        display_name: String,
        /// The email address; empty when the server sent none.
        email: String,
        /// The absolute URL of the avatar.
        avatar_url: Option<String>,
    },
}

impl std::fmt::Debug for SettingsCard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Guest => "Guest",
            Self::Unnamed => "Unnamed",
            Self::Known { .. } => "Known { .. }",
        })
    }
}

impl From<&model::Card> for SettingsCard {
    fn from(card: &model::Card) -> Self {
        match card {
            model::Card::Guest => Self::Guest,
            model::Card::Unnamed => Self::Unnamed,
            model::Card::Known(known) => Self::Known {
                display_name: known.display_name.clone(),
                email: known.email.clone(),
                avatar_url: known.avatar_url.clone(),
            },
        }
    }
}

/// A row of the hub that opens a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SettingsEntry {
    /// The second factor (`SET-C11`). Signed-in users only.
    Security,
    /// The book requests (`SET-C10`). Signed-in users only.
    BookRequests,
    /// The theme (`SET-C1`).
    Appearance,
    /// The reader values (`SET-C4`).
    Reading,
    /// The app lock (`SET-C12`), while `LOCK-C11` shows it.
    AppLock,
    /// The networks of the downloads (`SET-C8`).
    DownloadRules,
    /// The address of the server (`SET-C5`).
    Server,
    /// The version, the licences and the diagnostics (`SET-C14`).
    About,
}

impl From<model::Entry> for SettingsEntry {
    fn from(entry: model::Entry) -> Self {
        match entry {
            model::Entry::Security => Self::Security,
            model::Entry::BookRequests => Self::BookRequests,
            model::Entry::Appearance => Self::Appearance,
            model::Entry::Reading => Self::Reading,
            model::Entry::AppLock => Self::AppLock,
            model::Entry::DownloadRules => Self::DownloadRules,
            model::Entry::Server => Self::Server,
            model::Entry::About => Self::About,
        }
    }
}

/// The state of the settings hub and its pages.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SettingsHubState {
    /// The profile card.
    pub card: SettingsCard,
    /// The entries that show, in the order of the list.
    pub entries: Vec<SettingsEntry>,
    /// The theme of the app.
    pub theme: AppTheme,
    /// Whether sensitive content is shown.
    pub sensitive_content: SensitiveContent,
    /// The reader values, as `Preferences` gives them to the reader.
    pub reader: ReaderValues,
    /// The host of the server, with the port when it is not the default one. None only before
    /// the first set-up.
    pub server_host: Option<String>,
}

impl From<&model::State> for SettingsHubState {
    fn from(state: &model::State) -> Self {
        Self {
            card: SettingsCard::from(&state.card),
            entries: state.entries.iter().copied().map(Into::into).collect(),
            theme: state.theme,
            sensitive_content: state.sensitive_content,
            reader: state.reader.into(),
            server_host: state.server_host.clone(),
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait SettingsHubStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: SettingsHubState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn SettingsHubStateListener>);

impl Listener for StateSink {
    type Value = SettingsHubState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingState {
    state: watch::Receiver<model::State>,
}

impl Watched for WatchingState {
    type Value = SettingsHubState;

    fn current(&self) -> SettingsHubState {
        SettingsHubState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<SettingsHubState> {
        self.state.changed().await.ok()?;
        Some(SettingsHubState::from(&*self.state.borrow_and_update()))
    }
}

// The page of the download rules (#467).

/// The screen object of the download rules. Closing it ends its watches; a choice already made is
/// still stored.
#[derive(Debug, uniffi::Object)]
pub struct DownloadRulesScreen {
    page: RulesPage,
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
        self.gate.subscribe(watched, RulesSink(listener))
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

impl From<model::RulesPhase> for DownloadRulesPhase {
    fn from(phase: model::RulesPhase) -> Self {
        match phase {
            model::RulesPhase::Loading => Self::Loading,
            model::RulesPhase::Ready => Self::Ready,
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

impl From<model::RulesState> for DownloadRulesState {
    fn from(state: model::RulesState) -> Self {
        let model::ShownRules { phase, rules } = state.shown;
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
struct RulesSink(Arc<dyn DownloadRulesStateListener>);

impl Listener for RulesSink {
    type Value = DownloadRulesState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl Watched for RulesWatch {
    type Value = DownloadRulesState;

    fn current(&self) -> DownloadRulesState {
        Self::current(self).into()
    }

    async fn changed(&mut self) -> Option<DownloadRulesState> {
        Self::changed(self).await.map(Into::into)
    }
}

// The diagnostics of the about page (#425).

/// The diagnostics object of the about page (`SET-C14`). It has one command and no state.
#[derive(Debug, uniffi::Object)]
pub struct DiagnosticsScreen {
    diagnostics: Diagnostics,
    gate: Gate,
}

#[uniffi::export]
impl DiagnosticsScreen {
    /// Flushes the log and answers the paths of its files, newest first: the current one, then
    /// the rotated ones. Empty when nothing was logged. It needs no server.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command, or `Transient` when it stops
    /// meanwhile.
    pub async fn log_files(&self) -> Result<LogFileList, ErrorCode> {
        let diagnostics = self.diagnostics.clone();
        self.gate.run_cancellable(listed(diagnostics)).await
    }
}

/// The log files of the app.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LogFileList {
    /// The absolute path of each file, newest first.
    pub paths: Vec<String>,
}

/// Lists the files on a blocking thread, since the flush and the listing wait for the disk.
async fn listed(diagnostics: Diagnostics) -> Result<LogFileList, ErrorCode> {
    let files = tokio::task::spawn_blocking(move || diagnostics.log_files()).await;
    files
        .map(|paths| list_of(&paths))
        .map_err(|_| ErrorCode::Transient)
}

fn list_of(files: &[PathBuf]) -> LogFileList {
    let paths = files.iter().map(|path| path.to_string_lossy().into_owned());
    LogFileList {
        paths: paths.collect(),
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod screen_tests;
