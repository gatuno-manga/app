package com.gatuno.features.reader

import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.Preferences
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.reading.stored

/** The write command of [change]. The limits, the steps and the rule of the preset are the core's (#483). */
internal suspend fun Preferences.store(change: ReadingChange) =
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
