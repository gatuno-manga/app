//! `UniFFI` bindings of the `gatuno-preferences` crate: the theme choice and the reader values,
//! which Kotlin watches, and the write commands of the reader values (#483).
//!
//! Records, objects and error mapping go here and in no other file; a task that exports another
//! setting appends to it. The reader numbers cross as plain integers with their unit and where
//! each sits in its range (the addendum of ADR 0002): Kotlin never sends one back, since every
//! write of a number is a step command, so the limits stay in Rust.
//!
//! The types Kotlin would confuse with one of its own cross under a longer name: the theme
//! choice is `AppTheme` beside `ReaderTheme`, and the font family and the alignment are
//! `ReaderFontFamily` and `ReaderTextAlignment`, apart from the Compose types of those names.
//! The crate keeps its names; the aliases below are the only place that knows both.

use std::future::Future;
use std::panic::resume_unwind;
use std::path::Path;
use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_preferences::{
    DyslexiaPreset, FontFamily as ReaderFontFamily, Italics, ReaderNumber, ReaderTheme,
    ReadingRuler, Settings, StepDirection, StepLimit, TextAlignment as ReaderTextAlignment,
    Theme as AppTheme,
};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinError;

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `preferences` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Preferences {
    inner: Arc<Settings>,
    /// The write commands, in the order they were called.
    writes: mpsc::UnboundedSender<Write>,
    gate: Gate,
}

impl Preferences {
    /// Opens the settings over the file of the config record and the secret store, and starts
    /// the task that runs the write commands. The one place `gatuno_preferences` is built. A
    /// missing or corrupt file gives the defaults, so it cannot fail. It runs inside the
    /// runtime of `Core`.
    pub(crate) fn open(
        gate: Gate,
        file: &Path,
        secrets: Arc<dyn gatuno_session::SecretStore>,
    ) -> Self {
        let inner = Arc::new(gatuno_preferences::open(file.to_path_buf(), secrets));
        let (writes, queued) = mpsc::unbounded_channel();
        tokio::spawn(run_writes(Arc::clone(&inner), queued));
        Self {
            inner,
            writes,
            gate,
        }
    }

    /// The settings the content crate follows for the sensitive-content rule.
    pub(crate) fn shared_settings(&self) -> Arc<Settings> {
        Arc::clone(&self.inner)
    }

    /// The settings, for the test of the start order.
    #[cfg(test)]
    pub(crate) fn settings(&self) -> &Settings {
        &self.inner
    }

    /// Puts `command` in the queue now, before the first await of its caller, and answers the
    /// future of its result. Commands therefore apply in the order they were called: two quick
    /// taps cannot be stored the other way round. A refusing gate queues nothing.
    fn queue(&self, command: Command) -> impl Future<Output = Answer> + Send + 'static {
        let (reply, answer) = oneshot::channel();
        let queued = self.gate.enter().map_err(PreferencesError::from);
        let sent = queued.and_then(|()| self.send(Write { command, reply }));
        answered(sent, answer)
    }

    fn send(&self, write: Write) -> Answer {
        // The task ends only with the runtime of `Core`.
        self.writes.send(write).map_err(|_| stopped_core())
    }
}

// Kotlin has no way to turn the lock on but the settings page, whose rules prove the user first
// (#595), so the instrumented test of the prompt needs this one (#430).
#[cfg(feature = "test-probes")]
#[uniffi::export]
impl Preferences {
    /// Stores the lock as on, with no grace period and the device credential allowed.
    ///
    /// # Errors
    ///
    /// The protected store failed, or the code of the gate.
    pub fn probe_turn_lock_on(&self) -> Result<(), PreferencesError> {
        self.gate.enter()?;
        self.inner.recover(gatuno_preferences::LockValues {
            mode: gatuno_preferences::LockMode::Enabled,
            grace_seconds: 0,
            credential: gatuno_preferences::DeviceCredential::Allowed,
        })?;
        Ok(())
    }
}

/// What a write command answers.
type Answer = Result<(), PreferencesError>;

/// One write command of the reader values.
type Command =
    Box<dyn FnOnce(&Settings) -> Result<(), gatuno_preferences::PreferencesError> + Send>;

/// A queued command and where its result goes.
struct Write {
    command: Command,
    reply: oneshot::Sender<Result<Answer, JoinError>>,
}

/// A command the core stopped under: `Transient`, as the gate answers.
fn stopped_core() -> PreferencesError {
    ErrorCode::Transient.into()
}

/// The result of a queued command. Its panic goes on to Kotlin as the gate's does.
async fn answered(sent: Answer, answer: oneshot::Receiver<Result<Answer, JoinError>>) -> Answer {
    sent?;
    let done = answer.await.map_err(|_| stopped_core())?;
    done.map_err(unwound)?
}

fn unwound(failure: JoinError) -> PreferencesError {
    let cancelled = |_| stopped_core();
    failure
        .try_into_panic()
        .map_or_else(cancelled, |payload| resume_unwind(payload))
}

/// Runs the queued commands one at a time, in order, each on a blocking thread since a write
/// waits for the disk. It ends when the object is dropped, and releases the settings then.
async fn run_writes(settings: Arc<Settings>, mut queued: mpsc::UnboundedReceiver<Write>) {
    while let Some(write) = queued.recv().await {
        let target = Arc::clone(&settings);
        let command = write.command;
        let done = tokio::task::spawn_blocking(move || command(&target)).await;
        // A caller that left does not want the answer; the write happened all the same.
        write
            .reply
            .send(done.map(|result| result.map_err(Into::into)))
            .ok();
    }
}

#[uniffi::export]
impl Preferences {
    /// Tells `listener` the theme choice now and then each change, until the subscription is
    /// cancelled (`stream.rs`). The shell applies it to the Compose theme (`SET-C2`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_app_theme(
        &self,
        listener: Arc<dyn AppThemeListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.inner.theme().subscribe();
        self.gate.subscribe(watched, AppThemeSink(listener))
    }

    /// Tells `listener` the reader values now and then each change, until the subscription is
    /// cancelled (`stream.rs`). Every reader value comes in the one record.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_reader_values(
        &self,
        listener: Arc<dyn ReaderValuesListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.inner.reader().subscribe();
        self.gate.subscribe(watched, ReaderValuesSink(listener))
    }

    /// Stores the reader theme.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn set_reader_theme(&self, theme: ReaderTheme) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_reader_theme(theme));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Stores the font family of the reader.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn set_font_family(&self, family: ReaderFontFamily) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_font_family(family));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Stores the paragraph alignment of the reader.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn set_text_alignment(
        &self,
        alignment: ReaderTextAlignment,
    ) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_text_alignment(alignment));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Stores whether the reader draws italics ("suppress italics").
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn set_italics(&self, italics: Italics) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_italics(italics));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Stores whether the reading ruler is on.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn set_reading_ruler(&self, ruler: ReadingRuler) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_reading_ruler(ruler));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Moves one number of the reader by one step up or down. A step at a limit changes
    /// nothing and succeeds.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous value stays.
    pub async fn step_reader_number(
        &self,
        number: ReaderNumber,
        direction: StepDirection,
    ) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.step_reader(number, direction));
        let write = self.queue(command);
        self.gate.run(write).await
    }

    /// Turns the dyslexia preset on or off (`READ-C21`). A call for the state it already has
    /// changes nothing and succeeds.
    ///
    /// # Errors
    ///
    /// [`PreferencesError`]: the write failed, or the gate refused; the previous values stay.
    pub async fn set_dyslexia_preset(
        &self,
        preset: DyslexiaPreset,
    ) -> Result<(), PreferencesError> {
        let command: Command = Box::new(move |settings| settings.set_dyslexia_preset(preset));
        let write = self.queue(command);
        self.gate.run(write).await
    }
}

/// Why a write of a setting did not happen. The previous value stays, and the watched value
/// tells no change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum PreferencesError {
    /// The settings file could not be written.
    #[error("settings file write failed")]
    FileWrite,
    /// The settings file exists but could not be read, so the write was refused to keep its
    /// values; the next attempt reads it again.
    #[error("settings file unreadable")]
    FileUnreadable,
    /// The protected store failed in a way that may pass; try again.
    #[error("protected value store transient failure")]
    ProtectedTransient,
    /// The key of the protected store is gone; only recover starts over.
    #[error("protected value store key gone")]
    ProtectedKeyGone,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for PreferencesError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<gatuno_preferences::PreferencesError> for PreferencesError {
    fn from(error: gatuno_preferences::PreferencesError) -> Self {
        match error {
            gatuno_preferences::PreferencesError::FileWrite => Self::FileWrite,
            gatuno_preferences::PreferencesError::FileUnreadable => Self::FileUnreadable,
            gatuno_preferences::PreferencesError::ProtectedTransient => Self::ProtectedTransient,
            gatuno_preferences::PreferencesError::ProtectedKeyGone => Self::ProtectedKeyGone,
        }
    }
}

/// The theme choice of the app (`SET-C2`), `Theme` in the crate. Declared again here so
/// `UniFFI` implements its traits for the crate's type itself; the compiler checks that the
/// list matches.
#[uniffi::remote(Enum)]
pub enum AppTheme {
    System,
    Light,
    Dark,
    TrueDark,
    Dracula,
    Slate,
}

/// The font family of the text reader (`READ-C16`), `FontFamily` in the crate.
#[uniffi::remote(Enum)]
pub enum ReaderFontFamily {
    Serif,
    Sans,
    Lexend,
    Atkinson,
    OpenDyslexic,
}

/// The paragraph alignment of the text reader (`READ-C16`), `TextAlignment` in the crate.
#[uniffi::remote(Enum)]
pub enum ReaderTextAlignment {
    Left,
    Center,
    Justify,
}

/// The reader theme, one value for all readers (`READ-C17`).
#[uniffi::remote(Enum)]
pub enum ReaderTheme {
    Standard,
    Sepia,
    Cream,
    HighContrast,
}

/// Whether emphasised text is drawn in italics.
#[uniffi::remote(Enum)]
pub enum Italics {
    Shown,
    Suppressed,
}

/// Whether the reading ruler is on. The reader draws it.
#[uniffi::remote(Enum)]
pub enum ReadingRuler {
    Disabled,
    Enabled,
}

/// Whether the dyslexia preset is on.
#[uniffi::remote(Enum)]
pub enum DyslexiaPreset {
    Disabled,
    Enabled,
}

/// The stepped numbers of the reader, by name.
#[uniffi::remote(Enum)]
pub enum ReaderNumber {
    FontSize,
    LineHeight,
    LetterSpacing,
    WordSpacing,
    LineWidth,
}

/// The direction of one step.
#[uniffi::remote(Enum)]
pub enum StepDirection {
    Increase,
    Decrease,
}

/// Where a stepped number sits in its range: at the lower limit the "down" button is disabled,
/// at the upper limit the "up" button.
#[uniffi::remote(Enum)]
pub enum StepLimit {
    AtLower,
    Between,
    AtUpper,
}

/// The unit of a stepped number. The record carries it, so a stepper row that is handed one
/// [`StepperValue`] formats it without knowing which field of [`ReaderValues`] it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StepperUnit {
    /// Density-independent pixels (dp).
    DensityPixels,
    /// Tenths of the font size: 18 is a line height of 1.8.
    TenthsOfFontSize,
    /// Hundredths of an em: 5 is 0.05 em.
    HundredthsOfEm,
}

/// One stepped number, its unit and where it sits in its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct StepperValue {
    /// The number, in `unit`.
    pub value: u8,
    /// The unit of `value`.
    pub unit: StepperUnit,
    /// Whether it is at its lower or its upper limit.
    pub limit: StepLimit,
}

/// The line width limit: off, or a width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LineWidth {
    /// No limit.
    Off,
    /// The lines are at most this wide.
    Chars {
        /// The width in `ch`, the width of the glyph `0` in the reader font.
        chars: u8,
    },
}

impl From<gatuno_preferences::LineWidth> for LineWidth {
    fn from(width: gatuno_preferences::LineWidth) -> Self {
        width
            .chars()
            .map_or(Self::Off, |chars| Self::Chars { chars })
    }
}

/// The line width and where it sits in its range: off is the lower limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct LineWidthStepper {
    /// The line width.
    pub width: LineWidth,
    /// Whether it is at its lower or its upper limit.
    pub limit: StepLimit,
}

/// Every reader value, as the reader draws with it and the sheets show it. While the dyslexia
/// preset is on these are the active values, the ones the chip summary shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReaderValues {
    /// The reader theme.
    pub theme: ReaderTheme,
    /// The font family.
    pub font_family: ReaderFontFamily,
    /// The paragraph alignment.
    pub alignment: ReaderTextAlignment,
    /// Whether italics are drawn.
    pub italics: Italics,
    /// Whether the reading ruler is on.
    pub reading_ruler: ReadingRuler,
    /// Whether the dyslexia preset is on.
    pub dyslexia_preset: DyslexiaPreset,
    /// The font size in dp.
    pub font_size_dp: StepperValue,
    /// The line height in tenths of the font size: 18 is 1.8.
    pub line_height_tenths: StepperValue,
    /// The extra letter spacing in hundredths of an em: 5 is 0.05 em.
    pub letter_spacing_hundredths: StepperValue,
    /// The extra word spacing in hundredths of an em: 16 is 0.16 em.
    pub word_spacing_hundredths: StepperValue,
    /// The line width limit.
    pub line_width: LineWidthStepper,
}

impl From<gatuno_preferences::ReaderValues> for ReaderValues {
    fn from(values: gatuno_preferences::ReaderValues) -> Self {
        let style = values.style;
        let limit = |number| values.limit(number);
        let (size, height) = (values.font_size.get(), style.line_height.get());
        let (letters, words) = (style.letter_spacing.get(), style.word_spacing.get());
        Self {
            theme: style.theme,
            font_family: style.font_family,
            alignment: style.alignment,
            italics: style.italics,
            reading_ruler: style.reading_ruler,
            dyslexia_preset: values.preset(),
            font_size_dp: pixels(size, limit(ReaderNumber::FontSize)),
            line_height_tenths: tenths(height, limit(ReaderNumber::LineHeight)),
            letter_spacing_hundredths: hundredths(letters, limit(ReaderNumber::LetterSpacing)),
            word_spacing_hundredths: hundredths(words, limit(ReaderNumber::WordSpacing)),
            line_width: LineWidthStepper {
                width: style.line_width.into(),
                limit: limit(ReaderNumber::LineWidth),
            },
        }
    }
}

const fn pixels(value: u8, limit: StepLimit) -> StepperValue {
    let unit = StepperUnit::DensityPixels;
    StepperValue { value, unit, limit }
}

const fn tenths(value: u8, limit: StepLimit) -> StepperValue {
    let unit = StepperUnit::TenthsOfFontSize;
    StepperValue { value, unit, limit }
}

const fn hundredths(value: u8, limit: StepLimit) -> StepperValue {
    let unit = StepperUnit::HundredthsOfEm;
    StepperValue { value, unit, limit }
}

/// Who is told the theme choice. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait AppThemeListener: Send + Sync + std::fmt::Debug {
    /// The theme choice: the current one first, then each change.
    fn value(&self, theme: AppTheme) -> Result<(), ListenerFailure>;
    /// The settings are gone: no value follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// Who is told the reader values. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait ReaderValuesListener: Send + Sync + std::fmt::Debug {
    /// The reader values: the current ones first, then each change.
    fn value(&self, values: ReaderValues) -> Result<(), ListenerFailure>;
    /// The settings are gone: no value follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct AppThemeSink(Arc<dyn AppThemeListener>);

impl Listener for AppThemeSink {
    type Value = AppTheme;

    fn value(&self, value: AppTheme) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The bridge's listener over the interface Kotlin implements.
struct ReaderValuesSink(Arc<dyn ReaderValuesListener>);

impl Listener for ReaderValuesSink {
    type Value = gatuno_preferences::ReaderValues;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value.into())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl<T: Clone + Send + Sync + 'static> Watched for gatuno_preferences::Watch<T> {
    type Value = T;

    fn current(&self) -> T {
        Self::current(self)
    }

    async fn changed(&mut self) -> Option<T> {
        Self::changed(self).await
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
