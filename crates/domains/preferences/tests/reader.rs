//! The reader values on a temporary directory (#483): the limits, the steps, the clamps, the
//! unknown values, the step commands at the limits and the dyslexia preset.
//!
//! No test needs a network (`READ-O8`): the crate has no edge to `http`, and a value is read
//! from and written to the settings file alone.

#![cfg(test)]

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use gatuno_preferences::{
    DyslexiaPreset, FontFamily, Italics, LineWidth, PreferencesError, ReaderNumber, ReaderStyle,
    ReaderTheme, ReaderValues, ReadingRuler, Settings, StepDirection, StepLimit, TextAlignment,
    Watch, open,
};
use gatuno_testkit::FakeSecretStore;
use serde_json::Value;
use tempfile::TempDir;

use StepDirection::{Decrease, Increase};

/// More steps than the longest range has.
const MANY: usize = 40;

/// The change the watch has ready, without waiting: `None` when nothing changed.
fn ready<T: Clone + Send + Sync>(watch: &mut Watch<T>) -> Option<T> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(watch.changed()).poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => None,
    }
}

fn settings_at(path: &Path) -> Settings {
    open(path.to_path_buf(), Arc::new(FakeSecretStore::new()))
}

fn fresh() -> (TempDir, PathBuf, Settings) {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    let settings = settings_at(&path);
    (dir, path, settings)
}

/// The settings over a file whose `reader` group is `group`.
fn over(group: &str) -> (TempDir, PathBuf, Settings) {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    std::fs::write(&path, format!(r#"{{"version":1,"reader":{group}}}"#)).expect("ok");
    let settings = settings_at(&path);
    (dir, path, settings)
}

/// The values read from a file whose `reader` group is `group`.
fn stored(group: &str) -> ReaderValues {
    over(group).2.reader().get()
}

fn reader_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).expect("ok");
    serde_json::from_str::<Value>(&text).expect("ok")["reader"].clone()
}

/// The number as the type stores it; `None` is the line width when it is off.
const fn number_of(values: &ReaderValues, number: ReaderNumber) -> Option<u8> {
    match number {
        ReaderNumber::FontSize => Some(values.font_size.get()),
        ReaderNumber::LineHeight => Some(values.style.line_height.get()),
        ReaderNumber::LetterSpacing => Some(values.style.letter_spacing.get()),
        ReaderNumber::WordSpacing => Some(values.style.word_spacing.get()),
        ReaderNumber::LineWidth => values.style.line_width.chars(),
    }
}

type Choices = (
    ReaderTheme,
    FontFamily,
    TextAlignment,
    Italics,
    ReadingRuler,
);

const fn choices(style: &ReaderStyle) -> Choices {
    (
        style.theme,
        style.font_family,
        style.alignment,
        style.italics,
        style.reading_ruler,
    )
}

/// Line height, letter spacing, word spacing and line width, each as its type stores it.
const fn numbers(style: &ReaderStyle) -> [Option<u8>; 4] {
    [
        Some(style.line_height.get()),
        Some(style.letter_spacing.get()),
        Some(style.word_spacing.get()),
        style.line_width.chars(),
    ]
}

const DEFAULT_CHOICES: Choices = (
    ReaderTheme::Standard,
    FontFamily::Serif,
    TextAlignment::Left,
    Italics::Shown,
    ReadingRuler::Disabled,
);

/// Steps `number` many times and answers each value it passed, the one it started at first.
fn walk(settings: &Settings, number: ReaderNumber, direction: StepDirection) -> Vec<Option<u8>> {
    let mut seen = vec![number_of(&settings.reader().get(), number)];
    for _ in 0..MANY {
        settings.step_reader(number, direction).expect("ok");
        seen.push(number_of(&settings.reader().get(), number));
    }
    seen.dedup();
    seen
}

/// Every value from the lower limit to the upper one, as `walk` answers them.
fn range_of(number: ReaderNumber) -> Vec<Option<u8>> {
    let (_dir, _path, settings) = fresh();
    walk(&settings, number, Decrease);
    walk(&settings, number, Increase)
}

fn every(values: impl Iterator<Item = u8>) -> Vec<Option<u8>> {
    values.map(Some).collect()
}

#[test]
fn a_missing_file_gives_the_defaults_of_v0_4_1() {
    let (_dir, _path, settings) = fresh();
    let values = settings.reader().get();
    assert_eq!(values.font_size.get(), 19);
    assert_eq!(choices(&values.style), DEFAULT_CHOICES);
    assert_eq!(numbers(&values.style), [Some(18), Some(0), Some(0), None]);
    assert_eq!(values.preset(), DyslexiaPreset::Disabled);
    assert_eq!(values, ReaderValues::default());
}

#[test]
fn the_font_size_goes_from_14_to_28_in_steps_of_1() {
    assert_eq!(range_of(ReaderNumber::FontSize), every(14..=28));
}

#[test]
fn the_line_height_goes_from_12_to_22_tenths_in_steps_of_1() {
    assert_eq!(range_of(ReaderNumber::LineHeight), every(12..=22));
}

#[test]
fn the_letter_spacing_goes_from_0_to_10_hundredths_in_steps_of_1() {
    assert_eq!(range_of(ReaderNumber::LetterSpacing), every(0..=10));
}

#[test]
fn the_word_spacing_goes_from_0_to_32_hundredths_in_steps_of_2() {
    let expected = every((0..=32).step_by(2));
    assert_eq!(range_of(ReaderNumber::WordSpacing), expected);
}

#[test]
fn the_line_width_goes_from_off_then_40_to_100_in_steps_of_5() {
    let mut expected = vec![None];
    expected.extend(every((40..=100).step_by(5)));
    assert_eq!(range_of(ReaderNumber::LineWidth), expected);
}

#[test]
fn one_step_below_the_smallest_line_width_gives_off() {
    let (_dir, path, settings) = over(r#"{"line_width":40}"#);
    assert_eq!(settings.reader().get().style.line_width.chars(), Some(40));
    settings
        .step_reader(ReaderNumber::LineWidth, Decrease)
        .expect("ok");
    assert_eq!(settings.reader().get().style.line_width, LineWidth::Off);
    assert_eq!(reader_json(&path)["line_width"], "off");
    assert_eq!(
        settings_at(&path).reader().get().style.line_width,
        LineWidth::Off
    );
}

/// A step of `number` in `direction` changes nothing: not the value, not the file (which a
/// step at a limit does not even create), and no watcher is woken.
fn a_step_changes_nothing(settings: &Settings, path: &Path, step: (ReaderNumber, StepDirection)) {
    let before = (settings.reader().get(), std::fs::read(path).ok());
    let mut watcher = settings.reader().subscribe();
    settings.step_reader(step.0, step.1).expect("ok");
    assert_eq!(settings.reader().get(), before.0);
    assert_eq!(std::fs::read(path).ok(), before.1);
    assert_eq!(ready(&mut watcher), None);
}

/// At each limit of `number` the value says so and the step past it changes nothing; one step
/// back in, it says neither.
fn the_limits_hold(number: ReaderNumber) {
    let (_dir, path, settings) = fresh();
    walk(&settings, number, Decrease);
    assert_eq!(settings.reader().get().limit(number), StepLimit::AtLower);
    a_step_changes_nothing(&settings, &path, (number, Decrease));
    settings.step_reader(number, Increase).expect("ok");
    assert_eq!(settings.reader().get().limit(number), StepLimit::Between);
    walk(&settings, number, Increase);
    assert_eq!(settings.reader().get().limit(number), StepLimit::AtUpper);
    a_step_changes_nothing(&settings, &path, (number, Increase));
    settings.step_reader(number, Decrease).expect("ok");
    assert_eq!(settings.reader().get().limit(number), StepLimit::Between);
}

#[test]
fn a_font_size_step_at_a_limit_changes_nothing_and_the_value_says_at_limit() {
    the_limits_hold(ReaderNumber::FontSize);
}

#[test]
fn a_line_height_step_at_a_limit_changes_nothing_and_the_value_says_at_limit() {
    the_limits_hold(ReaderNumber::LineHeight);
}

#[test]
fn a_letter_spacing_step_at_a_limit_changes_nothing_and_the_value_says_at_limit() {
    the_limits_hold(ReaderNumber::LetterSpacing);
}

#[test]
fn a_word_spacing_step_at_a_limit_changes_nothing_and_the_value_says_at_limit() {
    the_limits_hold(ReaderNumber::WordSpacing);
}

#[test]
fn a_line_width_step_at_a_limit_changes_nothing_and_the_value_says_at_limit() {
    the_limits_hold(ReaderNumber::LineWidth);
}

#[test]
fn a_step_moves_only_its_own_number() {
    let (_dir, _path, settings) = fresh();
    for number in ReaderNumber::ALL {
        let before = settings.reader().get();
        settings.step_reader(number, Increase).expect("ok");
        let after = settings.reader().get();
        let moved =
            ReaderNumber::ALL.map(|other| number_of(&before, other) != number_of(&after, other));
        assert_eq!(moved, ReaderNumber::ALL.map(|other| other == number));
    }
}

#[test]
fn a_font_size_out_of_range_is_clamped_to_the_nearest_limit() {
    assert_eq!(stored(r#"{"font_size":13}"#).font_size.get(), 14);
    assert_eq!(stored(r#"{"font_size":29}"#).font_size.get(), 28);
    assert_eq!(stored(r#"{"font_size":-4}"#).font_size.get(), 14);
}

#[test]
fn a_line_height_out_of_range_is_clamped_to_the_nearest_limit() {
    assert_eq!(stored(r#"{"line_height":11}"#).style.line_height.get(), 12);
    assert_eq!(stored(r#"{"line_height":23}"#).style.line_height.get(), 22);
}

#[test]
fn a_letter_spacing_out_of_range_is_clamped_to_the_nearest_limit() {
    let spacing = |group| stored(group).style.letter_spacing.get();
    assert_eq!(spacing(r#"{"letter_spacing":-1}"#), 0);
    assert_eq!(spacing(r#"{"letter_spacing":11}"#), 10);
}

#[test]
fn a_word_spacing_out_of_range_is_clamped_to_the_nearest_limit() {
    let spacing = |group| stored(group).style.word_spacing.get();
    assert_eq!(spacing(r#"{"word_spacing":-1}"#), 0);
    assert_eq!(spacing(r#"{"word_spacing":33}"#), 32);
}

#[test]
fn a_line_width_out_of_range_is_clamped_to_the_nearest_limit() {
    let width = |group| stored(group).style.line_width.chars();
    assert_eq!(width(r#"{"line_width":39}"#), Some(40));
    assert_eq!(width(r#"{"line_width":0}"#), Some(40));
    assert_eq!(width(r#"{"line_width":101}"#), Some(100));
}

#[test]
fn a_number_at_the_ends_of_the_integer_types_is_clamped_and_not_a_failure() {
    let group = r#"{"font_size":18446744073709551615,"line_height":-9223372036854775808}"#;
    let values = stored(group);
    assert_eq!(values.font_size.get(), 28);
    assert_eq!(values.style.line_height.get(), 12);
}

#[test]
fn a_number_past_every_integer_type_is_clamped_and_not_a_failure() {
    let group = r#"{"font_size":18446744073709551616,"line_height":-9223372036854775809,
        "letter_spacing":1e300,"word_spacing":-1e300,"line_width":99999999999999999999999}"#;
    let values = stored(group);
    assert_eq!(values.font_size.get(), 28);
    assert_eq!(
        numbers(&values.style),
        [Some(12), Some(10), Some(0), Some(100)]
    );
}

#[test]
fn a_number_with_a_fraction_reads_as_the_default_also_out_of_range() {
    let values = stored(r#"{"font_size":99.5,"line_height":1.8,"letter_spacing":-0.5}"#);
    assert_eq!(values, ReaderValues::default());
}

#[test]
fn a_number_between_two_steps_reads_as_the_step_below() {
    let values = stored(r#"{"word_spacing":7,"line_width":43}"#);
    assert_eq!(values.style.word_spacing.get(), 6);
    assert_eq!(values.style.line_width.chars(), Some(40));
}

#[test]
fn a_value_of_the_wrong_type_reads_as_the_default() {
    let group = r#"{"font_size":"big","line_height":1.8,"theme":7,"line_width":true,
        "italics":null,"dyslexia_snapshot":"on"}"#;
    assert_eq!(stored(group), ReaderValues::default());
}

#[test]
fn a_reader_group_that_is_not_an_object_reads_as_defaults_and_a_write_replaces_it() {
    let (_dir, path, settings) = over("[1,2]");
    assert_eq!(settings.reader().get(), ReaderValues::default());
    settings.set_reader_theme(ReaderTheme::Sepia).expect("ok");
    assert_eq!(reader_json(&path)["theme"], "sepia");
}

const UNKNOWN: &str = r#"{"theme":"neon","font_family":"comic","alignment":"right",
    "italics":"bold","reading_ruler":"wide","line_width":"huge","font_size":99,
    "later":{"key":1}}"#;

#[test]
fn an_unknown_enum_value_reads_as_the_default() {
    let style = stored(UNKNOWN).style;
    assert_eq!(choices(&style), DEFAULT_CHOICES);
    assert_eq!(style.line_width, LineWidth::Off);
}

#[test]
fn an_unknown_value_stays_in_the_file_until_the_user_changes_that_setting() {
    let (_dir, path, settings) = over(UNKNOWN);
    let mut expected: Value = serde_json::from_str(UNKNOWN).expect("ok");
    settings.set_font_family(FontFamily::Lexend).expect("ok");
    expected["font_family"] = Value::from("lexend");
    assert_eq!(reader_json(&path), expected);
    settings.set_reader_theme(ReaderTheme::Cream).expect("ok");
    expected["theme"] = Value::from("cream");
    assert_eq!(reader_json(&path), expected);
}

#[test]
fn setting_the_value_an_unknown_one_reads_as_writes_nothing() {
    let (_dir, path, settings) = over(UNKNOWN);
    let before = std::fs::read(&path).expect("ok");
    settings
        .set_reader_theme(ReaderTheme::Standard)
        .expect("ok");
    settings
        .step_reader(ReaderNumber::FontSize, Increase)
        .expect("ok");
    assert_eq!(std::fs::read(&path).expect("ok"), before);
}

#[test]
fn a_write_of_a_reader_value_keeps_the_other_groups_of_the_file() {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    let text = r#"{"version":7,"appearance":{"theme":"dark"},"future":[1]}"#;
    std::fs::write(&path, text).expect("ok");
    let settings = settings_at(&path);
    settings.set_italics(Italics::Suppressed).expect("ok");
    let after: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("ok")).expect("ok");
    assert_eq!(after["version"], 7);
    assert_eq!(after["appearance"]["theme"], "dark");
    assert_eq!(after["future"][0], 1);
    assert_eq!(after["reader"]["italics"], "suppressed");
}

/// Values that differ from every default and from every preset value.
fn customised(settings: &Settings) {
    settings.set_reader_theme(ReaderTheme::Sepia).expect("ok");
    settings.set_font_family(FontFamily::Atkinson).expect("ok");
    settings
        .set_text_alignment(TextAlignment::Justify)
        .expect("ok");
    settings.set_italics(Italics::Suppressed).expect("ok");
    settings
        .set_reading_ruler(ReadingRuler::Enabled)
        .expect("ok");
    for number in ReaderNumber::ALL {
        settings.step_reader(number, Increase).expect("ok");
        settings.step_reader(number, Increase).expect("ok");
    }
    settings
        .set_reading_ruler(ReadingRuler::Disabled)
        .expect("ok");
    settings.set_italics(Italics::Shown).expect("ok");
}

#[test]
fn every_value_persists_across_a_reopen() {
    let (_dir, path, settings) = fresh();
    customised(&settings);
    settings.set_italics(Italics::Suppressed).expect("ok");
    settings
        .set_reading_ruler(ReadingRuler::Enabled)
        .expect("ok");
    let written = settings.reader().get();
    assert_eq!(written.font_size.get(), 21);
    assert_eq!(
        numbers(&written.style),
        [Some(20), Some(2), Some(4), Some(45)]
    );
    let expected = (
        ReaderTheme::Sepia,
        FontFamily::Atkinson,
        TextAlignment::Justify,
        Italics::Suppressed,
        ReadingRuler::Enabled,
    );
    assert_eq!(choices(&written.style), expected);
    assert_eq!(settings_at(&path).reader().get(), written);
}

fn fixture() -> ReaderValues {
    let dir = TempDir::new().expect("ok");
    let path = dir.path().join("settings.json");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/settings_v1_reader.json");
    std::fs::copy(fixture, &path).expect("ok");
    settings_at(&path).reader().get()
}

#[test]
fn the_fixture_reads_to_its_values_under_the_stored_names() {
    let values = fixture();
    let expected = (
        ReaderTheme::Sepia,
        FontFamily::Atkinson,
        TextAlignment::Justify,
        Italics::Suppressed,
        ReadingRuler::Enabled,
    );
    assert_eq!(values.font_size.get(), 22);
    assert_eq!(choices(&values.style), expected);
    assert_eq!(
        numbers(&values.style),
        [Some(21), Some(7), Some(30), Some(85)]
    );
}

#[test]
fn the_fixture_snapshot_reads_to_its_values_under_the_stored_names() {
    let kept = fixture().snapshot.expect("the preset is on");
    let expected = (
        ReaderTheme::HighContrast,
        FontFamily::OpenDyslexic,
        TextAlignment::Center,
        Italics::Shown,
        ReadingRuler::Disabled,
    );
    assert_eq!(choices(&kept), expected);
    assert_eq!(numbers(&kept), [Some(15), Some(2), Some(4), None]);
}

#[test]
fn the_preset_on_applies_its_values_and_keeps_the_font_size() {
    let (_dir, path, settings) = fresh();
    customised(&settings);
    let own = settings.reader().get();
    settings
        .set_dyslexia_preset(DyslexiaPreset::Enabled)
        .expect("ok");
    let active = settings.reader().get();
    assert_eq!(active.preset(), DyslexiaPreset::Enabled);
    assert_eq!(active.font_size, own.font_size);
    assert_eq!(active.style, ReaderStyle::DYSLEXIA);
    assert_eq!(active.snapshot, Some(own.style));
    assert_eq!(reader_json(&path)["dyslexia_snapshot"]["theme"], "sepia");
    assert_eq!(reader_json(&path)["theme"], "cream");
}

#[test]
fn the_preset_values_are_the_ones_of_the_parity_row() {
    let expected = (
        ReaderTheme::Cream,
        FontFamily::Lexend,
        TextAlignment::Left,
        Italics::Suppressed,
        ReadingRuler::Enabled,
    );
    assert_eq!(choices(&ReaderStyle::DYSLEXIA), expected);
    let preset = numbers(&ReaderStyle::DYSLEXIA);
    assert_eq!(preset, [Some(18), Some(5), Some(16), Some(60)]);
}

#[test]
fn the_preset_round_trip_restores_the_snapshot_and_keeps_the_current_font_size() {
    let (_dir, path, settings) = fresh();
    customised(&settings);
    let own = settings.reader().get();
    let preset = |state| settings.set_dyslexia_preset(state).expect("ok");
    preset(DyslexiaPreset::Enabled);
    // Changes made while the preset is on: the font size stays, the theme is discarded.
    settings
        .step_reader(ReaderNumber::FontSize, Increase)
        .expect("ok");
    settings
        .set_reader_theme(ReaderTheme::HighContrast)
        .expect("ok");
    preset(DyslexiaPreset::Disabled);
    let restored = settings.reader().get();
    let size = own.font_size.get().saturating_add(1);
    assert_eq!((restored.style, restored.snapshot), (own.style, None));
    assert_eq!(restored.font_size.get(), size);
    assert_eq!(reader_json(&path).get("dyslexia_snapshot"), None);
    assert_eq!(settings_at(&path).reader().get(), restored);
}

#[test]
fn the_preset_and_its_snapshot_survive_a_restart() {
    let (_dir, path, settings) = fresh();
    customised(&settings);
    let own = settings.reader().get();
    settings
        .set_dyslexia_preset(DyslexiaPreset::Enabled)
        .expect("ok");
    let reopened = settings_at(&path);
    assert_eq!(reopened.reader().get(), settings.reader().get());
    reopened
        .set_dyslexia_preset(DyslexiaPreset::Disabled)
        .expect("ok");
    assert_eq!(reopened.reader().get(), own);
}

#[test]
fn the_preset_command_for_the_state_it_has_changes_nothing() {
    let (_dir, path, settings) = fresh();
    customised(&settings);
    let before = std::fs::read(&path).expect("ok");
    settings
        .set_dyslexia_preset(DyslexiaPreset::Disabled)
        .expect("ok");
    assert_eq!(std::fs::read(&path).expect("ok"), before);
    settings
        .set_dyslexia_preset(DyslexiaPreset::Enabled)
        .expect("ok");
    let active = settings.reader().get();
    // A second "on" must not snapshot the preset values over the user's own.
    settings
        .set_dyslexia_preset(DyslexiaPreset::Enabled)
        .expect("ok");
    assert_eq!(settings.reader().get(), active);
    assert_eq!(
        reader_json(&path)["dyslexia_snapshot"]["font_family"],
        "atkinson"
    );
}

#[test]
fn a_snapshot_is_read_by_the_rule_of_every_other_value() {
    let group = r#"{"dyslexia_snapshot":{"theme":"neon","line_height":99,"word_spacing":4}}"#;
    let kept = stored(group).snapshot.expect("the preset is on");
    assert_eq!(kept.theme, ReaderTheme::Standard);
    assert_eq!(kept.line_height.get(), 22);
    assert_eq!(kept.word_spacing.get(), 4);
    assert_eq!(kept.font_family, FontFamily::Serif);
}

#[test]
fn a_late_watcher_sees_the_current_values_first_and_then_a_change() {
    let (_dir, _path, settings) = fresh();
    settings.set_reader_theme(ReaderTheme::Sepia).expect("ok");
    let mut late = settings.reader().subscribe();
    assert_eq!(late.current().style.theme, ReaderTheme::Sepia);
    settings
        .step_reader(ReaderNumber::FontSize, Increase)
        .expect("ok");
    let told = ready(&mut late).expect("a change");
    assert_eq!(told.font_size.get(), 20);
    assert_eq!(told.limit(ReaderNumber::FontSize), StepLimit::Between);
}

#[test]
fn every_reader_theme_reads_back_after_a_reopen() {
    let (_dir, path, settings) = fresh();
    let themes = [
        ReaderTheme::Sepia,
        ReaderTheme::Cream,
        ReaderTheme::HighContrast,
        ReaderTheme::Standard,
    ];
    for theme in themes {
        settings.set_reader_theme(theme).expect("ok");
        assert_eq!(settings_at(&path).reader().get().style.theme, theme);
    }
}

#[test]
fn every_font_family_reads_back_after_a_reopen() {
    let (_dir, path, settings) = fresh();
    let families = [
        FontFamily::Sans,
        FontFamily::Lexend,
        FontFamily::Atkinson,
        FontFamily::OpenDyslexic,
        FontFamily::Serif,
    ];
    for family in families {
        settings.set_font_family(family).expect("ok");
        assert_eq!(settings_at(&path).reader().get().style.font_family, family);
    }
}

#[test]
fn every_alignment_reads_back_after_a_reopen() {
    let (_dir, path, settings) = fresh();
    let alignments = [
        TextAlignment::Center,
        TextAlignment::Justify,
        TextAlignment::Left,
    ];
    for alignment in alignments {
        settings.set_text_alignment(alignment).expect("ok");
        assert_eq!(settings_at(&path).reader().get().style.alignment, alignment);
    }
}

/// Every stored name, pinned: renaming one would read every file that holds it as the default.
#[test]
fn every_choice_is_stored_under_its_pinned_name() {
    let themes = ["standard", "sepia", "cream", "high_contrast"];
    assert_eq!(THEMES.map(ReaderTheme::as_wire), themes);
    let families = ["serif", "sans", "lexend", "atkinson", "open_dyslexic"];
    assert_eq!(FAMILIES.map(FontFamily::as_wire), families);
    let alignments = ["left", "center", "justify"];
    assert_eq!(ALIGNMENTS.map(TextAlignment::as_wire), alignments);
    let italics = [Italics::Shown, Italics::Suppressed].map(Italics::as_wire);
    assert_eq!(italics, ["shown", "suppressed"]);
    let rulers = [ReadingRuler::Disabled, ReadingRuler::Enabled].map(ReadingRuler::as_wire);
    assert_eq!(rulers, ["off", "on"]);
}

#[test]
fn every_pinned_name_reads_back_to_its_choice() {
    let themes = ["standard", "sepia", "cream", "high_contrast"];
    assert_eq!(themes.map(ReaderTheme::from_wire), THEMES.map(Some));
    let families = ["serif", "sans", "lexend", "atkinson", "open_dyslexic"];
    assert_eq!(families.map(FontFamily::from_wire), FAMILIES.map(Some));
    let alignments = ["left", "center", "justify"];
    assert_eq!(
        alignments.map(TextAlignment::from_wire),
        ALIGNMENTS.map(Some)
    );
    let italics = ["shown", "suppressed"].map(Italics::from_wire);
    assert_eq!(italics, [Italics::Shown, Italics::Suppressed].map(Some));
    let rulers = ["off", "on"].map(ReadingRuler::from_wire);
    assert_eq!(
        rulers,
        [ReadingRuler::Disabled, ReadingRuler::Enabled].map(Some)
    );
}

const THEMES: [ReaderTheme; 4] = [
    ReaderTheme::Standard,
    ReaderTheme::Sepia,
    ReaderTheme::Cream,
    ReaderTheme::HighContrast,
];

const FAMILIES: [FontFamily; 5] = [
    FontFamily::Serif,
    FontFamily::Sans,
    FontFamily::Lexend,
    FontFamily::Atkinson,
    FontFamily::OpenDyslexic,
];

const ALIGNMENTS: [TextAlignment; 3] = [
    TextAlignment::Left,
    TextAlignment::Center,
    TextAlignment::Justify,
];

/// The settings over a path that cannot be written: its parent is a file.
fn unwritable() -> (TempDir, Settings) {
    let dir = TempDir::new().expect("ok");
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "a file, not a directory").expect("ok");
    let settings = settings_at(&blocker.join("settings.json"));
    (dir, settings)
}

#[test]
fn a_failed_write_keeps_the_previous_values_and_returns_a_typed_error() {
    let (_dir, settings) = unwritable();
    let mut watcher = settings.reader().subscribe();
    let failed = Err(PreferencesError::FileWrite);
    assert_eq!(settings.set_reader_theme(ReaderTheme::Sepia), failed);
    assert_eq!(
        settings.step_reader(ReaderNumber::FontSize, Increase),
        failed
    );
    assert_eq!(
        settings.set_dyslexia_preset(DyslexiaPreset::Enabled),
        failed
    );
    assert_eq!(settings.reader().get(), ReaderValues::default());
    assert_eq!(ready(&mut watcher), None);
    assert_eq!(watcher.current(), ReaderValues::default());
}

#[test]
fn a_write_that_works_after_a_failed_one_stores_only_its_own_change() {
    let dir = TempDir::new().expect("ok");
    let parent = dir.path().join("settings");
    std::fs::write(&parent, "a file, not a directory").expect("ok");
    let path = parent.join("settings.json");
    let settings = settings_at(&path);
    let failed = settings.set_reader_theme(ReaderTheme::Sepia);
    assert_eq!(failed, Err(PreferencesError::FileWrite));
    std::fs::remove_file(&parent).expect("ok");
    settings.set_italics(Italics::Suppressed).expect("ok");
    assert_eq!(settings.reader().get().style.theme, ReaderTheme::Standard);
    assert!(reader_json(&path).get("theme").is_none());
    assert_eq!(reader_json(&path)["italics"], "suppressed");
}

#[test]
fn two_writers_at_once_lose_no_step() {
    let (_dir, path, settings) = fresh();
    let settings = Arc::new(settings);
    let step = |number| {
        let shared = Arc::clone(&settings);
        std::thread::spawn(move || (0..3).try_for_each(|_| shared.step_reader(number, Increase)))
    };
    let workers = [
        ReaderNumber::FontSize,
        ReaderNumber::FontSize,
        ReaderNumber::LineHeight,
    ]
    .map(step);
    for worker in workers {
        worker.join().expect("ok").expect("ok");
    }
    let values = settings_at(&path).reader().get();
    assert_eq!(values.font_size.get(), 25);
    assert_eq!(values.style.line_height.get(), 21);
    assert_eq!(settings.reader().get(), values);
}
