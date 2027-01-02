package com.gatuno.designsystem.reading

import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.StepDirection
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingStep
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme

// From the values of the reading controls to those the write commands of the core take.

fun ReadingTheme.stored(): ReaderTheme = ReaderTheme.entries.first { it.shown() == this }

fun ReadingFont.stored(): ReaderFontFamily = ReaderFontFamily.entries.first { it.shown() == this }

fun ReadingAlignment.stored(): ReaderTextAlignment = ReaderTextAlignment.entries.first { it.shown() == this }

fun ReadingNumber.stored(): ReaderNumber =
    when (this) {
        ReadingNumber.FontSize -> ReaderNumber.FONT_SIZE
        ReadingNumber.LineHeight -> ReaderNumber.LINE_HEIGHT
        ReadingNumber.LetterSpacing -> ReaderNumber.LETTER_SPACING
        ReadingNumber.WordSpacing -> ReaderNumber.WORD_SPACING
        ReadingNumber.LineWidth -> ReaderNumber.LINE_WIDTH
    }

fun ReadingStep.stored(): StepDirection =
    when (this) {
        ReadingStep.Decrease -> StepDirection.DECREASE
        ReadingStep.Increase -> StepDirection.INCREASE
    }

/** What [ReadingChange] writes, so that the last write of the same thing is known. */
val ReadingChange.setting: Any
    get() = if (this is ReadingChange.Step) number else this::class
