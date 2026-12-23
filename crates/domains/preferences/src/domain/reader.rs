//! The reader values (`READ-C16` to `READ-C22`): the closed enums, the stepped numbers with
//! their limits, step and default in one place, and the dyslexia preset rule.
//!
//! Every number is an integer in the unit its type names: the workspace lints forbid float
//! arithmetic, and the screen converts to dp and em when it draws. Every default is the v0.4.1
//! default (`lib/features/reading/domain/entities/reader_preferences.dart` at that tag).

wire_enum! {
    /// The font family of the text reader (`READ-C16`). Default: serif.
    FontFamily {
        /// The serif reading face.
        Serif => "serif",
        /// The sans-serif face.
        Sans => "sans",
        /// Lexend.
        Lexend => "lexend",
        /// Atkinson Hyperlegible.
        Atkinson => "atkinson",
        /// `OpenDyslexic`.
        OpenDyslexic => "open_dyslexic",
    } default Serif
}

wire_enum! {
    /// The paragraph alignment (`READ-C16`). Default: left.
    TextAlignment {
        /// Aligned left.
        Left => "left",
        /// Centered.
        Center => "center",
        /// Justified.
        Justify => "justify",
    } default Left
}

wire_enum! {
    /// The reader theme, one value for all readers (`READ-C17`). Default: standard.
    ReaderTheme {
        /// Follows the app theme.
        Standard => "standard",
        /// Sepia.
        Sepia => "sepia",
        /// Cream.
        Cream => "cream",
        /// High contrast.
        HighContrast => "high_contrast",
    } default Standard
}

wire_enum! {
    /// Whether emphasised text is drawn in italics (`READ-C20`, "suppress italics"). Default:
    /// shown.
    Italics {
        /// Italics are drawn.
        Shown => "shown",
        /// Emphasised text is drawn as regular text.
        Suppressed => "suppressed",
    } default Shown
}

wire_enum! {
    /// Whether the reading ruler is on (`READ-C20`). The reader draws it. Default: off.
    ReadingRuler {
        /// No ruler.
        Disabled => "off",
        /// The ruler is drawn.
        Enabled => "on",
    } default Disabled
}

/// Whether the dyslexia preset is on (`READ-C21`). It is on exactly while a snapshot is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DyslexiaPreset {
    /// The preset is off.
    #[default]
    Disabled,
    /// The preset is on.
    Enabled,
}

/// The direction of one step of a stepped number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepDirection {
    /// One step towards the upper limit.
    Increase,
    /// One step towards the lower limit.
    Decrease,
}

/// Where a stepped number sits in its range, so a screen can disable a stepper button without
/// knowing the limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepLimit {
    /// At the lower limit: a step down changes nothing.
    AtLower,
    /// Between the limits.
    Between,
    /// At the upper limit: a step up changes nothing.
    AtUpper,
}

/// The stepped numbers of the reader, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReaderNumber {
    /// The font size.
    FontSize,
    /// The line height.
    LineHeight,
    /// The letter spacing.
    LetterSpacing,
    /// The word spacing.
    WordSpacing,
    /// The line width.
    LineWidth,
}

impl ReaderNumber {
    /// Every stepped number.
    pub const ALL: [Self; 5] = [
        Self::FontSize,
        Self::LineHeight,
        Self::LetterSpacing,
        Self::WordSpacing,
        Self::LineWidth,
    ];
}

/// The limits and the step of one number. Every value of the type sits on `min + n * step`.
#[derive(Debug, Clone, Copy)]
struct Range {
    min: u8,
    max: u8,
    step: u8,
}

impl Range {
    /// The value of the range nearest to `raw`: a number outside it becomes the nearest limit,
    /// and one between two steps the step below it.
    fn nearest(self, raw: i64) -> u8 {
        let inside = raw.clamp(i64::from(self.min), i64::from(self.max));
        let value = u8::try_from(inside).unwrap_or(self.min);
        let past_step = value
            .saturating_sub(self.min)
            .checked_rem(self.step)
            .unwrap_or(0);
        value.saturating_sub(past_step)
    }

    fn stepped(self, value: u8, direction: StepDirection) -> u8 {
        match direction {
            StepDirection::Increase => value.saturating_add(self.step).min(self.max),
            StepDirection::Decrease => value.saturating_sub(self.step).max(self.min),
        }
    }

    const fn limit(self, value: u8) -> StepLimit {
        match (value <= self.min, value >= self.max) {
            (true, _) => StepLimit::AtLower,
            (false, true) => StepLimit::AtUpper,
            (false, false) => StepLimit::Between,
        }
    }
}

/// Declares a stepped number: a newtype over `u8` with its limits, step and default.
macro_rules! stepped {
    ($(#[$meta:meta])* $name:ident { min $min:literal, max $max:literal, step $step:literal, default $default:literal }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(u8);

        impl $name {
            /// The lower limit.
            pub const MIN: Self = Self($min);
            /// The upper limit.
            pub const MAX: Self = Self($max);
            /// The size of one step.
            pub const STEP: u8 = $step;

            const RANGE: Range = Range {
                min: $min,
                max: $max,
                step: $step,
            };

            /// The value nearest to `raw`: a number out of range is clamped to the nearest
            /// limit.
            #[must_use]
            pub fn nearest(raw: i64) -> Self {
                Self(Self::RANGE.nearest(raw))
            }

            /// The number, in the unit of the type.
            #[must_use]
            pub const fn get(self) -> u8 {
                self.0
            }

            /// One step in `direction`; a step at a limit gives the same value.
            #[must_use]
            pub fn stepped(self, direction: StepDirection) -> Self {
                Self(Self::RANGE.stepped(self.0, direction))
            }

            /// Where the value sits in its range.
            #[must_use]
            pub const fn limit(self) -> StepLimit {
                Self::RANGE.limit(self.0)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self($default)
            }
        }
    };
}

stepped! {
    /// The font size in dp (`READ-C18`): 14 to 28, step 1, default 19.
    FontSize { min 14, max 28, step 1, default 19 }
}

stepped! {
    /// The line height in tenths of the font size (`READ-C18`): 12 to 22 (1.2 to 2.2), step 1,
    /// default 18 (1.8).
    LineHeight { min 12, max 22, step 1, default 18 }
}

stepped! {
    /// The extra letter spacing in hundredths of an em (`READ-C19`): 0 to 10, step 1,
    /// default 0.
    LetterSpacing { min 0, max 10, step 1, default 0 }
}

stepped! {
    /// The extra word spacing in hundredths of an em (`READ-C19`): 0 to 32, step 2, default 0.
    WordSpacing { min 0, max 32, step 2, default 0 }
}

stepped! {
    /// A line width in `ch`, the width of the glyph `0` (`READ-C19`): 40 to 100, step 5. It
    /// has no meaning by itself: [`LineWidth`] is the setting, whose default is off.
    LineChars { min 40, max 100, step 5, default 40 }
}

/// The line width limit (`READ-C19`): off, or a width. Off sits one step below the smallest
/// width. Default: off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineWidth {
    /// No limit.
    #[default]
    Off,
    /// The lines are at most this wide.
    Chars(LineChars),
}

impl LineWidth {
    /// The width nearest to `raw`. A stored number never reads as off: one below the smallest
    /// width is clamped to it, as every other number is.
    #[must_use]
    pub fn nearest(raw: i64) -> Self {
        Self::Chars(LineChars::nearest(raw))
    }

    /// The width in `ch`, or `None` when the limit is off.
    #[must_use]
    pub const fn chars(self) -> Option<u8> {
        match self {
            Self::Off => None,
            Self::Chars(chars) => Some(chars.get()),
        }
    }

    /// One step in `direction`: a step down from the smallest width gives off, a step up from
    /// off the smallest width, and a step at a limit the same value.
    #[must_use]
    pub fn stepped(self, direction: StepDirection) -> Self {
        match (self, direction) {
            (Self::Off, StepDirection::Increase) => Self::Chars(LineChars::MIN),
            (Self::Off | Self::Chars(LineChars::MIN), StepDirection::Decrease) => Self::Off,
            (Self::Chars(chars), _) => Self::Chars(chars.stepped(direction)),
        }
    }

    /// Where the value sits in its range: off is the lower limit.
    #[must_use]
    pub const fn limit(self) -> StepLimit {
        match self {
            Self::Off => StepLimit::AtLower,
            Self::Chars(LineChars::MAX) => StepLimit::AtUpper,
            Self::Chars(_) => StepLimit::Between,
        }
    }
}

/// The reader values the dyslexia preset replaces: every value but the font size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReaderStyle {
    /// The reader theme.
    pub theme: ReaderTheme,
    /// The font family.
    pub font_family: FontFamily,
    /// The paragraph alignment.
    pub alignment: TextAlignment,
    /// The line height.
    pub line_height: LineHeight,
    /// The extra letter spacing.
    pub letter_spacing: LetterSpacing,
    /// The extra word spacing.
    pub word_spacing: WordSpacing,
    /// The line width limit.
    pub line_width: LineWidth,
    /// Whether italics are drawn.
    pub italics: Italics,
    /// Whether the reading ruler is on.
    pub reading_ruler: ReadingRuler,
}

impl ReaderStyle {
    /// The values of the dyslexia preset (`READ-C21`): cream theme, Lexend, left, line height
    /// 1.8, letters +0.05 em, words +0.16 em, 60 ch, no italics, ruler on.
    pub const DYSLEXIA: Self = Self {
        theme: ReaderTheme::Cream,
        font_family: FontFamily::Lexend,
        alignment: TextAlignment::Left,
        line_height: LineHeight(18),
        letter_spacing: LetterSpacing(5),
        word_spacing: WordSpacing(16),
        line_width: LineWidth::Chars(LineChars(60)),
        italics: Italics::Suppressed,
        reading_ruler: ReadingRuler::Enabled,
    };
}

/// Every reader value: the font size, the style, and what the dyslexia preset replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReaderValues {
    /// The font size. The preset never touches it.
    pub font_size: FontSize,
    /// The active values: the ones the reader draws with and the chip summary shows.
    pub style: ReaderStyle,
    /// The values the preset replaced, kept exactly while the preset is on.
    pub snapshot: Option<ReaderStyle>,
}

impl ReaderValues {
    /// Whether the dyslexia preset is on.
    #[must_use]
    pub const fn preset(&self) -> DyslexiaPreset {
        match self.snapshot {
            Some(_) => DyslexiaPreset::Enabled,
            None => DyslexiaPreset::Disabled,
        }
    }

    /// The values with `style` as the active style.
    #[must_use]
    pub const fn with_style(self, style: ReaderStyle) -> Self {
        Self { style, ..self }
    }

    /// Turns the preset on or off (`READ-C21`). On keeps the current style as the snapshot and
    /// applies [`ReaderStyle::DYSLEXIA`]; off restores the snapshot. Neither touches the font
    /// size, so the current one stays. A call for the state the preset already has changes
    /// nothing; a change made while it is on is a plain change, and off discards it.
    #[must_use]
    pub const fn with_preset(self, preset: DyslexiaPreset) -> Self {
        match (preset, self.snapshot) {
            (DyslexiaPreset::Enabled, None) => Self {
                style: ReaderStyle::DYSLEXIA,
                snapshot: Some(self.style),
                ..self
            },
            (DyslexiaPreset::Disabled, Some(kept)) => Self {
                style: kept,
                snapshot: None,
                ..self
            },
            (DyslexiaPreset::Enabled, Some(_)) | (DyslexiaPreset::Disabled, None) => self,
        }
    }

    /// One step of `number` in `direction`; a step at a limit changes nothing.
    #[must_use]
    pub fn stepped(mut self, number: ReaderNumber, direction: StepDirection) -> Self {
        let style = &mut self.style;
        let (height, letters) = (style.line_height, style.letter_spacing);
        match number {
            ReaderNumber::FontSize => self.font_size = self.font_size.stepped(direction),
            ReaderNumber::LineHeight => style.line_height = height.stepped(direction),
            ReaderNumber::LetterSpacing => style.letter_spacing = letters.stepped(direction),
            ReaderNumber::WordSpacing => style.word_spacing = style.word_spacing.stepped(direction),
            ReaderNumber::LineWidth => style.line_width = style.line_width.stepped(direction),
        }
        self
    }

    /// Where `number` sits in its range.
    #[must_use]
    pub const fn limit(&self, number: ReaderNumber) -> StepLimit {
        match number {
            ReaderNumber::FontSize => self.font_size.limit(),
            ReaderNumber::LineHeight => self.style.line_height.limit(),
            ReaderNumber::LetterSpacing => self.style.letter_spacing.limit(),
            ReaderNumber::WordSpacing => self.style.word_spacing.limit(),
            ReaderNumber::LineWidth => self.style.line_width.limit(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::reader::{
        LetterSpacing, LineChars, LineHeight, LineWidth, Range, ReaderStyle, WordSpacing,
    };

    #[test]
    fn a_number_between_two_steps_reads_as_the_step_below() {
        let range = Range {
            min: 40,
            max: 100,
            step: 5,
        };
        assert_eq!(range.nearest(43), 40);
        assert_eq!(range.nearest(99), 95);
        assert_eq!(range.nearest(100), 100);
        assert_eq!(WordSpacing::nearest(7).get(), 6);
    }

    #[test]
    fn the_extremes_of_the_integer_are_clamped() {
        assert_eq!(LineHeight::nearest(i64::MIN), LineHeight::MIN);
        assert_eq!(LineHeight::nearest(i64::MAX), LineHeight::MAX);
    }

    /// The preset is written with the tuple constructors, which check nothing: each number has
    /// to be a value `nearest` would give.
    #[test]
    fn the_preset_numbers_are_values_of_their_ranges() {
        let preset = ReaderStyle::DYSLEXIA;
        assert_eq!(preset.line_height, LineHeight::nearest(18));
        assert_eq!(preset.letter_spacing, LetterSpacing::nearest(5));
        assert_eq!(preset.word_spacing, WordSpacing::nearest(16));
        assert_eq!(preset.line_width, LineWidth::Chars(LineChars::nearest(60)));
    }
}
