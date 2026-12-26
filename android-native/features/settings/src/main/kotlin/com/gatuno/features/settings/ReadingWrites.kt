package com.gatuno.features.settings

import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.StepDirection
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingStep
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme

/** What [ReadingChange] writes, so that the last write of the same thing is known. */
internal val ReadingChange.setting: Any
    get() = if (this is ReadingChange.Step) number else this::class

internal suspend fun SettingsHubScreen.store(change: ReadingChange) =
    when (change) {
        is ReadingChange.Theme -> setReaderTheme(change.theme.stored())
        is ReadingChange.Font -> setFontFamily(change.font.stored())
        is ReadingChange.Alignment -> setTextAlignment(change.alignment.stored())
        is ReadingChange.Step -> stepReaderNumber(change.number.stored(), change.step.stored())
        is ReadingChange.SuppressItalics -> setItalics(if (change.on) Italics.SUPPRESSED else Italics.SHOWN)
        is ReadingChange.Ruler -> setReadingRuler(if (change.on) ReadingRuler.ENABLED else ReadingRuler.DISABLED)
        is ReadingChange.DyslexiaPreset ->
            setDyslexiaPreset(if (change.on) DyslexiaPreset.ENABLED else DyslexiaPreset.DISABLED)
    }

private fun ReadingTheme.stored(): ReaderTheme = ReaderTheme.entries.first { it.shown() == this }

private fun ReadingFont.stored(): ReaderFontFamily = ReaderFontFamily.entries.first { it.shown() == this }

private fun ReadingAlignment.stored(): ReaderTextAlignment = ReaderTextAlignment.entries.first { it.shown() == this }

private fun ReadingNumber.stored(): ReaderNumber =
    when (this) {
        ReadingNumber.FontSize -> ReaderNumber.FONT_SIZE
        ReadingNumber.LineHeight -> ReaderNumber.LINE_HEIGHT
        ReadingNumber.LetterSpacing -> ReaderNumber.LETTER_SPACING
        ReadingNumber.WordSpacing -> ReaderNumber.WORD_SPACING
        ReadingNumber.LineWidth -> ReaderNumber.LINE_WIDTH
    }

private fun ReadingStep.stored(): StepDirection =
    when (this) {
        ReadingStep.Decrease -> StepDirection.DECREASE
        ReadingStep.Increase -> StepDirection.INCREASE
    }
