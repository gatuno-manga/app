package com.gatuno.designsystem.components.molecules.reading

import androidx.compose.runtime.Immutable

// The values of the reading controls, in types of this module: the settings (#576) and the sheets of
// the reader (#484) map those of the core to these (`designsystem.reading`), so a control knows none of them.

/** The themes of the reader (`READ-C17`). [Standard] follows the theme of the app. */
enum class ReadingTheme { Standard, Sepia, Cream, HighContrast }

/** The font families of the text reader (`READ-C16`). */
enum class ReadingFont { Serif, Sans, Lexend, Atkinson, OpenDyslexic }

/** The alignments of the text reader (`READ-C16`). */
enum class ReadingAlignment { Left, Center, Justify }

/** The numbers that change by steps (`READ-C18`, `READ-C19`). */
enum class ReadingNumber { FontSize, LineHeight, LetterSpacing, WordSpacing, LineWidth }

enum class ReadingStep { Decrease, Increase }

/** Where a number is in its range. At a limit the button towards it is disabled. */
enum class StepPlace { AtLower, Between, AtUpper }

/**
 * A number and where it is in its range. The font size is in dp, the line height in tenths of the
 * font size, the spacings in hundredths of an em and the line width in characters, where null is no
 * limit.
 */
@Immutable
data class SteppedValue(
    val value: Int?,
    val place: StepPlace,
)

/** Every value the reading controls show. */
@Immutable
data class ReadingValues(
    val theme: ReadingTheme,
    val font: ReadingFont,
    val alignment: ReadingAlignment,
    val numbers: Map<ReadingNumber, SteppedValue>,
    val italicsSuppressed: Boolean,
    val rulerOn: Boolean,
    val dyslexiaPresetOn: Boolean,
) {
    fun number(number: ReadingNumber): SteppedValue = numbers.getValue(number)
}

/** What a tap on a reading control asks for. The caller stores it and then shows the new values. */
sealed interface ReadingChange {
    data class Theme(
        val theme: ReadingTheme,
    ) : ReadingChange

    data class Font(
        val font: ReadingFont,
    ) : ReadingChange

    data class Alignment(
        val alignment: ReadingAlignment,
    ) : ReadingChange

    /** One step of [number]: a control does no arithmetic on a value. */
    data class Step(
        val number: ReadingNumber,
        val step: ReadingStep,
    ) : ReadingChange

    data class SuppressItalics(
        val on: Boolean,
    ) : ReadingChange

    data class Ruler(
        val on: Boolean,
    ) : ReadingChange

    data class DyslexiaPreset(
        val on: Boolean,
    ) : ReadingChange
}
