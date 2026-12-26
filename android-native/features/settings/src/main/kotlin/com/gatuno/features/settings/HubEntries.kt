package com.gatuno.features.settings

import androidx.annotation.StringRes
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.core.ffi.SettingsEntry

/**
 * Where an entry of the settings list opens, or `null` while there is no page to open: its row is then
 * not drawn. This is the one place that decides it. The task that builds a page puts its destination
 * here, and nothing else of the list changes.
 */
internal fun destinationOf(entry: SettingsEntry): Destination? =
    when (entry) {
        SettingsEntry.SECURITY -> Destination.MfaSettings
        SettingsEntry.BOOK_REQUESTS -> null // Destination.RequestsList, with its screen
        SettingsEntry.APPEARANCE -> null // Destination.Appearance, with #576
        SettingsEntry.READING -> null // Destination.Reading, with #576
        SettingsEntry.APP_LOCK -> null // Destination.AppLock, with #595
        SettingsEntry.DOWNLOAD_RULES -> Destination.DownloadRules
        SettingsEntry.SERVER -> null // the page of the server form, with #423
        SettingsEntry.ABOUT -> null // Destination.About, after #893: the log it exports names no account first
    }

/** The groups of the list, each under its [caption]. */
internal enum class HubGroup(
    @param:StringRes val caption: Int,
) {
    Account(R.string.settings_hub_account),
    General(R.string.settings_settings_general_section),
    Device(R.string.settings_hub_device),
    App(R.string.settings_hub_app),
}

internal val SettingsEntry.group: HubGroup
    get() =
        when (this) {
            SettingsEntry.SECURITY, SettingsEntry.BOOK_REQUESTS -> HubGroup.Account
            SettingsEntry.APPEARANCE, SettingsEntry.READING -> HubGroup.General
            SettingsEntry.APP_LOCK, SettingsEntry.DOWNLOAD_RULES -> HubGroup.Device
            SettingsEntry.SERVER, SettingsEntry.ABOUT -> HubGroup.App
        }

/** Where the profile card opens. The app crate would send a guest to sign-in and back to the profile. */
internal fun destinationOf(card: SettingsCard): Destination =
    if (card is SettingsCard.Guest) Destination.SignIn(null) else Destination.Profile
