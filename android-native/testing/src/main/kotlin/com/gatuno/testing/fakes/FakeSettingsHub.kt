package com.gatuno.testing.fakes

import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.SensitiveContent
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.core.ffi.SettingsHubStateListener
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
open class FakeSettingsHubScreen(
    first: SettingsHubState = settingsHub(),
) : SettingsHubScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): SettingsHubState = script.state

    override fun subscribeState(listener: SettingsHubStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun close() = script.close()
}
