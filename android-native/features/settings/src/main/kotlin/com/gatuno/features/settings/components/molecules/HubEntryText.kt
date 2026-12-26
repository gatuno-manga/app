package com.gatuno.features.settings.components.molecules

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.NoteIcons
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.features.settings.R

/** What the row of [entry] says. */
@Composable
internal fun textOf(
    entry: SettingsEntry,
    state: SettingsHubState,
): ListItemText = ListItemText(stringResource(titleOf(entry)), descriptionOf(entry, state))

@StringRes
private fun titleOf(entry: SettingsEntry): Int =
    when (entry) {
        SettingsEntry.SECURITY -> R.string.settings_hub_two_factor
        SettingsEntry.BOOK_REQUESTS -> R.string.settings_settings_book_requests
        SettingsEntry.APPEARANCE -> R.string.settings_hub_appearance
        SettingsEntry.READING -> R.string.settings_settings_reading_section
        SettingsEntry.APP_LOCK -> R.string.settings_hub_app_lock
        SettingsEntry.DOWNLOAD_RULES -> R.string.settings_settings_download_network
        SettingsEntry.SERVER -> R.string.settings_hub_server
        SettingsEntry.ABOUT -> R.string.settings_about_title
    }

/** Two rows say what is chosen now: the theme and the server. */
@Composable
private fun descriptionOf(
    entry: SettingsEntry,
    state: SettingsHubState,
): String =
    when (entry) {
        SettingsEntry.SECURITY -> stringResource(R.string.settings_settings_mfa_desc)
        SettingsEntry.BOOK_REQUESTS -> stringResource(R.string.settings_settings_book_requests_desc)
        SettingsEntry.APPEARANCE -> stringResource(R.string.settings_hub_theme, stringResource(nameOf(state.theme)))
        SettingsEntry.READING -> stringResource(R.string.settings_hub_reading_desc)
        SettingsEntry.APP_LOCK -> stringResource(R.string.settings_settings_app_lock_desc)
        SettingsEntry.DOWNLOAD_RULES -> stringResource(R.string.settings_settings_download_network_desc)
        SettingsEntry.SERVER -> state.serverHost.orEmpty()
        SettingsEntry.ABOUT -> stringResource(R.string.settings_hub_about_desc)
    }

@StringRes
internal fun nameOf(theme: AppTheme): Int =
    when (theme) {
        AppTheme.SYSTEM -> R.string.settings_settings_theme_system
        AppTheme.LIGHT -> R.string.settings_settings_theme_light
        AppTheme.DARK -> R.string.settings_settings_theme_dark
        AppTheme.TRUE_DARK -> R.string.settings_settings_theme_true_dark
        AppTheme.DRACULA -> R.string.settings_settings_theme_dracula
        AppTheme.SLATE -> R.string.settings_settings_theme_slate
    }

internal fun iconOf(entry: SettingsEntry): ImageVector =
    when (entry) {
        SettingsEntry.SECURITY -> ActionIcons.OpenApp
        SettingsEntry.BOOK_REQUESTS -> ListIcons.Document
        SettingsEntry.APPEARANCE -> ListIcons.Theme
        SettingsEntry.READING -> ShellIcons.Browse
        SettingsEntry.APP_LOCK -> ListIcons.Lock
        SettingsEntry.DOWNLOAD_RULES -> ListIcons.Download
        SettingsEntry.SERVER -> ListIcons.Server
        SettingsEntry.ABOUT -> NoteIcons.Info
    }
