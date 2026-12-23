//! The `reader` group of the settings file, typed on read and patched on write.
//!
//! ```json
//! "reader": {
//!   "font_size": 19, "theme": "standard", "font_family": "serif", "alignment": "left",
//!   "line_height": 18, "letter_spacing": 0, "word_spacing": 0, "line_width": "off",
//!   "italics": "shown", "reading_ruler": "off",
//!   "dyslexia_snapshot": { the same keys without "font_size" }
//! }
//! ```
//!
//! A number is an integer in the unit of its type; `line_width` is `"off"` or an integer. A
//! missing key, a name this build does not know and a value of the wrong JSON type read as the
//! default; a number out of range reads as the nearest limit, however large. None of them fails
//! the read.
//! `dyslexia_snapshot` is present exactly while the preset is on.

use serde_json::{Map, Value};

use crate::domain::{
    FontFamily, FontSize, Italics, LetterSpacing, LineHeight, LineWidth, ReaderStyle, ReaderTheme,
    ReaderValues, ReadingRuler, TextAlignment, WordSpacing,
};

const FONT_SIZE: &str = "font_size";
const SNAPSHOT: &str = "dyslexia_snapshot";
const LINE_WIDTH_OFF: &str = "off";

/// The keys of a style, in the order of [`style_entries`].
const STYLE_KEYS: [&str; 9] = [
    "theme",
    "font_family",
    "alignment",
    "line_height",
    "letter_spacing",
    "word_spacing",
    "line_width",
    "italics",
    "reading_ruler",
];

type Object = Map<String, Value>;

fn text<'object>(object: &'object Object, key: &str) -> Option<&'object str> {
    object.get(key)?.as_str()
}

/// Two to the power of 63, the first number past `i64`.
const PAST_I64: f64 = 9_223_372_036_854_775_808.0;

/// Minus two to the power of 63, the smallest `i64`. An integer of the file this small is read
/// as an `i64` before this is asked.
const FIRST_I64: f64 = -9_223_372_036_854_775_808.0;

/// A number `i64` cannot hold, as the nearest `i64`. `serde_json` keeps one up to `u64::MAX` as
/// an integer and a larger or a smaller one as a float. It is still a number out of range, not
/// a missing value, and the caller clamps it. Any other float, such as `1.8`, is `None`: this
/// build writes integers only, so it reads as the default.
fn saturated(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    match (number >= PAST_I64, number <= FIRST_I64) {
        (true, _) => Some(i64::MAX),
        (false, true) => Some(i64::MIN),
        (false, false) => None,
    }
}

/// An integer of the file.
fn integer_of(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| saturated(value))
}

fn integer(object: &Object, key: &str) -> Option<i64> {
    object.get(key).and_then(integer_of)
}

/// A choice: a missing key and a name this build does not know are the default.
fn choice<T: Default>(object: &Object, key: &str, from_wire: fn(&str) -> Option<T>) -> T {
    text(object, key).and_then(from_wire).unwrap_or_default()
}

/// A number: a missing key and a value that is not an integer are the default, and an integer
/// out of range is the nearest limit.
fn number<T: Default>(object: &Object, key: &str, nearest: fn(i64) -> T) -> T {
    integer(object, key).map_or_else(T::default, nearest)
}

fn line_width_value(width: LineWidth) -> Value {
    width
        .chars()
        .map_or_else(|| Value::from(LINE_WIDTH_OFF), Value::from)
}

fn style(object: &Object) -> ReaderStyle {
    let [
        theme,
        family,
        alignment,
        height,
        letters,
        words,
        width,
        italics,
        ruler,
    ] = STYLE_KEYS;
    ReaderStyle {
        theme: choice(object, theme, ReaderTheme::from_wire),
        font_family: choice(object, family, FontFamily::from_wire),
        alignment: choice(object, alignment, TextAlignment::from_wire),
        line_height: number(object, height, LineHeight::nearest),
        letter_spacing: number(object, letters, LetterSpacing::nearest),
        word_spacing: number(object, words, WordSpacing::nearest),
        // `"off"` is not an integer, so it reads as the default, which is off.
        line_width: number(object, width, LineWidth::nearest),
        italics: choice(object, italics, Italics::from_wire),
        reading_ruler: choice(object, ruler, ReadingRuler::from_wire),
    }
}

/// The values of a style as they are stored, in the order of [`STYLE_KEYS`].
fn style_entries(style: &ReaderStyle) -> [Value; 9] {
    [
        Value::from(style.theme.as_wire()),
        Value::from(style.font_family.as_wire()),
        Value::from(style.alignment.as_wire()),
        Value::from(style.line_height.get()),
        Value::from(style.letter_spacing.get()),
        Value::from(style.word_spacing.get()),
        line_width_value(style.line_width),
        Value::from(style.italics.as_wire()),
        Value::from(style.reading_ruler.as_wire()),
    ]
}

fn snapshot_object(style: &ReaderStyle) -> Value {
    let entries = STYLE_KEYS.into_iter().zip(style_entries(style));
    Value::Object(
        entries
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// The reader values of the `reader` group; `None` when the file has no such object.
pub(super) fn read(group: Option<&Object>) -> ReaderValues {
    let Some(object) = group else {
        return ReaderValues::default();
    };
    let kept = object.get(SNAPSHOT).and_then(Value::as_object);
    ReaderValues {
        font_size: number(object, FONT_SIZE, FontSize::nearest),
        style: style(object),
        snapshot: kept.map(style),
    }
}

fn write_snapshot(object: &mut Object, snapshot: Option<&ReaderStyle>) {
    match snapshot {
        Some(kept) => object.insert(SNAPSHOT.to_owned(), snapshot_object(kept)),
        None => object.remove(SNAPSHOT),
    };
}

/// Writes into the `reader` group the keys whose value differs between `was` and `now`. A key
/// whose value did not change is left as the file has it, so a name or a number this build
/// reads as something else stays until the user changes that setting.
pub(super) fn write(object: &mut Object, was: &ReaderValues, now: &ReaderValues) {
    if was.font_size != now.font_size {
        object.insert(FONT_SIZE.to_owned(), Value::from(now.font_size.get()));
    }
    let before = style_entries(&was.style);
    let after = STYLE_KEYS.into_iter().zip(style_entries(&now.style));
    let changed = after.zip(before).filter(|((_, new), old)| new != old);
    object.extend(changed.map(|((key, new), _)| (key.to_owned(), new)));
    if was.snapshot != now.snapshot {
        write_snapshot(object, now.snapshot.as_ref());
    }
}
