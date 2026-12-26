package com.gatuno.testing.fakes

import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.SensitiveContent
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.core.ffi.SettingsHubStateListener
import com.gatuno.core.ffi.StepDirection
import com.gatuno.core.ffi.Subscription

/** What the core shows for [card] on a device with a screen lock: a guest has no entry of the account. */
fun settingsHub(card: SettingsCard = SettingsCard.Guest): SettingsHubState {
    val ofAccount = setOf(SettingsEntry.SECURITY, SettingsEntry.BOOK_REQUESTS)
    return SettingsHubState(
        card = card,
        entries = SettingsEntry.entries.filter { card != SettingsCard.Guest || it !in ofAccount },
        theme = AppTheme.SYSTEM,
        sensitiveContent = SensitiveContent.HIDDEN,
        reader = readerValues(),
        serverHost = "gatuno.example",
    )
}

/** A [SettingsHubScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#575). */
@Suppress("TooManyFunctions") // one per command, mirroring `SettingsHubScreen`
open class FakeSettingsHubScreen(
    first: SettingsHubState = settingsHub(),
) : SettingsHubScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): SettingsHubState = script.state

    override fun subscribeState(listener: SettingsHubStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override suspend fun setTheme(theme: AppTheme) = script.command<Unit>("setTheme", theme)

    override suspend fun setSensitiveContent(choice: SensitiveContent) =
        script.command<Unit>("setSensitiveContent", choice)

    override suspend fun setReaderTheme(theme: ReaderTheme) = script.command<Unit>("setReaderTheme", theme)

    override suspend fun setFontFamily(family: ReaderFontFamily) = script.command<Unit>("setFontFamily", family)

    override suspend fun setTextAlignment(alignment: ReaderTextAlignment) =
        script.command<Unit>("setTextAlignment", alignment)

    override suspend fun setItalics(italics: Italics) = script.command<Unit>("setItalics", italics)

    override suspend fun setReadingRuler(ruler: ReadingRuler) = script.command<Unit>("setReadingRuler", ruler)

    override suspend fun setDyslexiaPreset(preset: DyslexiaPreset) = script.command<Unit>("setDyslexiaPreset", preset)

    override suspend fun stepReaderNumber(
        number: ReaderNumber,
        direction: StepDirection,
    ) = script.command<Unit>("stepReaderNumber", number, direction)

    override fun close() = script.close()
}
