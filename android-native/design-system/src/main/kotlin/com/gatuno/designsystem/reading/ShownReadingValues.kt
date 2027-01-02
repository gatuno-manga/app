package com.gatuno.designsystem.reading

import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.LineWidthStepper
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.components.molecules.reading.StepPlace
import com.gatuno.designsystem.components.molecules.reading.SteppedValue

// From the reader values of the core to those of the reading controls, which know no type of it: for the
// reading page of the settings (#576) and the sheets of the reader (#484).

fun ReaderValues.shown(): ReadingValues =
    ReadingValues(
        theme = theme.shown(),
        font = fontFamily.shown(),
        alignment = alignment.shown(),
        numbers =
            mapOf(
                ReadingNumber.FontSize to fontSizeDp.shown(),
                ReadingNumber.LineHeight to lineHeightTenths.shown(),
                ReadingNumber.LetterSpacing to letterSpacingHundredths.shown(),
                ReadingNumber.WordSpacing to wordSpacingHundredths.shown(),
                ReadingNumber.LineWidth to lineWidth.shown(),
            ),
        italicsSuppressed = italics == Italics.SUPPRESSED,
        rulerOn = readingRuler == ReadingRuler.ENABLED,
        dyslexiaPresetOn = dyslexiaPreset == DyslexiaPreset.ENABLED,
    )

private fun StepperValue.shown() = SteppedValue(value.toInt(), limit.shown())

private fun LineWidthStepper.shown() = SteppedValue((width as? LineWidth.Chars)?.chars?.toInt(), limit.shown())

private fun StepLimit.shown(): StepPlace =
    when (this) {
        StepLimit.AT_LOWER -> StepPlace.AtLower
        StepLimit.BETWEEN -> StepPlace.Between
        StepLimit.AT_UPPER -> StepPlace.AtUpper
    }

fun ReaderTheme.shown(): ReadingTheme =
    when (this) {
        ReaderTheme.STANDARD -> ReadingTheme.Standard
        ReaderTheme.SEPIA -> ReadingTheme.Sepia
        ReaderTheme.CREAM -> ReadingTheme.Cream
        ReaderTheme.HIGH_CONTRAST -> ReadingTheme.HighContrast
    }

fun ReaderFontFamily.shown(): ReadingFont =
    when (this) {
        ReaderFontFamily.SERIF -> ReadingFont.Serif
        ReaderFontFamily.SANS -> ReadingFont.Sans
        ReaderFontFamily.LEXEND -> ReadingFont.Lexend
        ReaderFontFamily.ATKINSON -> ReadingFont.Atkinson
        ReaderFontFamily.OPEN_DYSLEXIC -> ReadingFont.OpenDyslexic
    }

fun ReaderTextAlignment.shown(): ReadingAlignment =
    when (this) {
        ReaderTextAlignment.LEFT -> ReadingAlignment.Left
        ReaderTextAlignment.CENTER -> ReadingAlignment.Center
        ReaderTextAlignment.JUSTIFY -> ReadingAlignment.Justify
    }
