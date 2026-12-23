//! Tests of the preferences binding: the two values go through the bridge, the reader record
//! carries the limits, and each command writes through the gate.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Waker};
use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_preferences::{
    DyslexiaPreset, FontFamily, Italics, ReaderNumber, ReaderStyle, ReaderTheme, ReadingRuler,
    StepDirection, StepLimit, TextAlignment, Theme,
};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

use super::{
    AppThemeListener, LineWidth, Preferences, PreferencesError, ReaderValues, ReaderValuesListener,
    StepperUnit, StepperValue,
};
use crate::gate::Gate;
use crate::stream::ListenerFailure;

/// Only reached when the binding is broken.
const LIMIT: Duration = Duration::from_secs(30);

/// A secret store with nothing in it.
#[derive(Debug)]
struct Empty;

impl SecretStore for Empty {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

/// Notes each value it is told, and `None` for `closed`.
#[derive(Debug)]
struct Heard<T>(Mutex<Sender<Option<T>>>);

impl<T> Heard<T> {
    fn note(&self, told: Option<T>) {
        let calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        calls.send(told).ok();
        drop(calls);
    }
}

impl AppThemeListener for Heard<Theme> {
    fn value(&self, theme: Theme) -> Result<(), ListenerFailure> {
        self.note(Some(theme));
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(None);
        Ok(())
    }
}

impl ReaderValuesListener for Heard<ReaderValues> {
    fn value(&self, values: ReaderValues) -> Result<(), ListenerFailure> {
        self.note(Some(values));
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(None);
        Ok(())
    }
}

fn listener<T>() -> (Arc<Heard<T>>, Receiver<Option<T>>) {
    let (calls, told) = channel();
    (Arc::new(Heard(Mutex::new(calls))), told)
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// The binding over a settings file in a new directory, on an open gate.
fn binding(runtime: &Runtime) -> (TempDir, Preferences) {
    let directory = TempDir::new().unwrap();
    let file = directory.path().join("settings.json");
    let gate = Gate::new(runtime.handle().clone());
    let _context = runtime.enter();
    (directory, Preferences::open(gate, &file, Arc::new(Empty)))
}

/// The binding over a file that cannot be written: its parent is a file.
fn unwritable(runtime: &Runtime) -> (TempDir, Preferences) {
    let directory = TempDir::new().unwrap();
    let blocker = directory.path().join("blocker");
    std::fs::write(&blocker, "a file, not a directory").unwrap();
    let gate = Gate::new(runtime.handle().clone());
    let file = blocker.join("settings.json");
    let _context = runtime.enter();
    (directory, Preferences::open(gate, &file, Arc::new(Empty)))
}

fn record(binding: &Preferences) -> ReaderValues {
    binding.inner.reader().get().into()
}

#[test]
fn the_listener_is_told_the_theme_now_and_then_each_change() {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    binding.inner.set_theme(Theme::Dark).unwrap();
    let (heard, told) = listener();
    let subscription = binding.subscribe_app_theme(heard).unwrap();
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), Some(Theme::Dark));
    binding.inner.set_theme(Theme::Light).unwrap();
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), Some(Theme::Light));
    drop(subscription);
}

#[test]
fn the_listener_is_told_the_reader_values_now_and_then_each_change() {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    let (heard, told) = listener();
    let subscription = binding.subscribe_reader_values(heard).unwrap();
    let first = told.recv_timeout(LIMIT).unwrap().unwrap();
    assert_eq!(first, gatuno_preferences::ReaderValues::default().into());
    let step = binding.step_reader_number(ReaderNumber::FontSize, StepDirection::Increase);
    runtime.block_on(step).unwrap();
    let second = told.recv_timeout(LIMIT).unwrap().unwrap();
    assert_eq!(second.font_size_dp.value, 20);
    assert_eq!(second, record(&binding));
    drop(subscription);
}

#[test]
fn the_listeners_are_told_closed_when_the_settings_are_gone() {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    let (themes, told_theme) = listener::<Theme>();
    let (readers, told_reader) = listener::<ReaderValues>();
    let subscriptions = (
        binding.subscribe_app_theme(themes).unwrap(),
        binding.subscribe_reader_values(readers).unwrap(),
    );
    assert!(told_theme.recv_timeout(LIMIT).unwrap().is_some());
    assert!(told_reader.recv_timeout(LIMIT).unwrap().is_some());
    drop(binding);
    assert_eq!(told_theme.recv_timeout(LIMIT).unwrap(), None);
    assert_eq!(told_reader.recv_timeout(LIMIT).unwrap(), None);
    drop(subscriptions);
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

#[test]
fn the_default_record_has_the_values_of_v0_4_1_in_their_units() {
    let values = ReaderValues::from(gatuno_preferences::ReaderValues::default());
    assert_eq!(values.font_size_dp, pixels(19, StepLimit::Between));
    assert_eq!(values.line_height_tenths, tenths(18, StepLimit::Between));
    let none = hundredths(0, StepLimit::AtLower);
    assert_eq!(values.letter_spacing_hundredths, none);
    assert_eq!(values.word_spacing_hundredths, none);
    assert_eq!(values.line_width.width, LineWidth::Off);
    assert_eq!(values.line_width.limit, StepLimit::AtLower);
    assert_eq!(values.dyslexia_preset, DyslexiaPreset::Disabled);
}

/// The record after `number` was stepped in `direction` until it stopped.
fn at_limit(number: ReaderNumber, direction: StepDirection) -> ReaderValues {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    for _ in 0..40 {
        let step = binding.step_reader_number(number, direction);
        runtime.block_on(step).unwrap();
    }
    record(&binding)
}

#[test]
fn the_record_says_at_which_limit_each_number_is() {
    let (raise, lower) = (StepDirection::Increase, StepDirection::Decrease);
    let size = |direction| at_limit(ReaderNumber::FontSize, direction).font_size_dp;
    assert_eq!(size(lower), pixels(14, StepLimit::AtLower));
    assert_eq!(size(raise), pixels(28, StepLimit::AtUpper));
    let height = |direction| at_limit(ReaderNumber::LineHeight, direction).line_height_tenths;
    assert_eq!(height(lower), tenths(12, StepLimit::AtLower));
    assert_eq!(height(raise), tenths(22, StepLimit::AtUpper));
}

#[test]
fn the_record_says_at_which_limit_each_spacing_is() {
    let raise = StepDirection::Increase;
    let letters = at_limit(ReaderNumber::LetterSpacing, raise).letter_spacing_hundredths;
    assert_eq!(letters, hundredths(10, StepLimit::AtUpper));
    let words = at_limit(ReaderNumber::WordSpacing, raise).word_spacing_hundredths;
    assert_eq!(words, hundredths(32, StepLimit::AtUpper));
    let width = at_limit(ReaderNumber::LineWidth, raise).line_width;
    assert_eq!(width.width, LineWidth::Chars { chars: 100 });
    assert_eq!(width.limit, StepLimit::AtUpper);
}

type Call<'call> = Pin<Box<dyn Future<Output = Result<(), PreferencesError>> + 'call>>;

/// One command per theme, each polled once in call order, as a Kotlin `suspend` call is when
/// it is made. None has finished yet when the next one is called.
fn called_back_to_back<'call>(
    binding: &'call Preferences,
    themes: &[ReaderTheme],
) -> Vec<Call<'call>> {
    let mut context = Context::from_waker(Waker::noop());
    let call = |theme: &ReaderTheme| -> Call<'call> { Box::pin(binding.set_reader_theme(*theme)) };
    let mut calls: Vec<Call<'call>> = themes.iter().map(call).collect();
    for call in &mut calls {
        let _first = call.as_mut().poll(&mut context);
    }
    calls
}

#[test]
fn commands_called_back_to_back_apply_in_the_order_they_were_called() {
    let runtime = runtime();
    let (directory, binding) = binding(&runtime);
    let round = [
        ReaderTheme::Sepia,
        ReaderTheme::HighContrast,
        ReaderTheme::Standard,
        ReaderTheme::Cream,
    ];
    let themes = round.repeat(10);
    for call in called_back_to_back(&binding, &themes) {
        runtime.block_on(call).unwrap();
    }
    assert_eq!(record(&binding).theme, ReaderTheme::Cream);
    let file = std::fs::read_to_string(directory.path().join("settings.json")).unwrap();
    assert!(file.contains(r#""theme": "cream""#), "{file}");
}

#[test]
fn each_set_command_reaches_the_settings() {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    let theme = binding.set_reader_theme(ReaderTheme::Sepia);
    runtime.block_on(theme).unwrap();
    let family = binding.set_font_family(FontFamily::Atkinson);
    runtime.block_on(family).unwrap();
    let alignment = binding.set_text_alignment(TextAlignment::Justify);
    runtime.block_on(alignment).unwrap();
    runtime
        .block_on(binding.set_italics(Italics::Suppressed))
        .unwrap();
    let ruler = binding.set_reading_ruler(ReadingRuler::Enabled);
    runtime.block_on(ruler).unwrap();
    let values = record(&binding);
    let choices = (values.theme, values.font_family, values.alignment);
    let expected = (
        ReaderTheme::Sepia,
        FontFamily::Atkinson,
        TextAlignment::Justify,
    );
    assert_eq!(choices, expected);
    let switches = (values.italics, values.reading_ruler);
    assert_eq!(switches, (Italics::Suppressed, ReadingRuler::Enabled));
}

#[test]
fn the_preset_command_turns_the_preset_on_and_off() {
    let runtime = runtime();
    let (_directory, binding) = binding(&runtime);
    let turned = |state| runtime.block_on(binding.set_dyslexia_preset(state));
    turned(DyslexiaPreset::Enabled).unwrap();
    let active = record(&binding);
    assert_eq!(active.dyslexia_preset, DyslexiaPreset::Enabled);
    assert_eq!(binding.inner.reader().get().style, ReaderStyle::DYSLEXIA);
    assert_eq!(active.line_width.width, LineWidth::Chars { chars: 60 });
    turned(DyslexiaPreset::Disabled).unwrap();
    let own = gatuno_preferences::ReaderValues::default().into();
    assert_eq!(record(&binding), own);
}

#[test]
fn a_write_that_fails_answers_the_typed_error_and_tells_no_change() {
    let runtime = runtime();
    let (_directory, binding) = unwritable(&runtime);
    let (heard, told) = listener::<ReaderValues>();
    let subscription = binding.subscribe_reader_values(heard).unwrap();
    let first = told.recv_timeout(LIMIT).unwrap();
    let failed = runtime.block_on(binding.set_reader_theme(ReaderTheme::Sepia));
    assert_eq!(failed, Err(PreferencesError::FileWrite));
    assert_eq!(Some(record(&binding)), first);
    // The next call is `closed`: the failed write told no value.
    drop(binding);
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), None);
    drop(subscription);
}

#[test]
fn a_refusing_gate_fails_every_command_and_subscription_and_writes_nothing() {
    let runtime = runtime();
    let (directory, binding) = binding(&runtime);
    binding.gate.refuse(ErrorCode::ChangingServer);
    let code = ErrorCode::ChangingServer;
    let refused = Err(PreferencesError::Shared { code });
    let step = binding.step_reader_number(ReaderNumber::FontSize, StepDirection::Increase);
    assert_eq!(runtime.block_on(step), refused);
    let preset = binding.set_dyslexia_preset(DyslexiaPreset::Enabled);
    assert_eq!(runtime.block_on(preset), refused);
    let (themes, _told) = listener::<Theme>();
    assert_eq!(binding.subscribe_app_theme(themes).map(drop), Err(code));
    let (readers, _told) = listener::<ReaderValues>();
    assert_eq!(
        binding.subscribe_reader_values(readers).map(drop),
        Err(code)
    );
    assert!(!Path::new(&directory.path().join("settings.json")).exists());
}

#[test]
fn each_error_of_the_crate_keeps_its_own_variant() {
    use gatuno_preferences::PreferencesError as Inner;
    let mapped = [
        Inner::FileWrite,
        Inner::FileUnreadable,
        Inner::ProtectedTransient,
        Inner::ProtectedKeyGone,
    ]
    .map(PreferencesError::from);
    let expected = [
        PreferencesError::FileWrite,
        PreferencesError::FileUnreadable,
        PreferencesError::ProtectedTransient,
        PreferencesError::ProtectedKeyGone,
    ];
    assert_eq!(mapped, expected);
}
