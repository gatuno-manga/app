package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.gatuno.designsystem.components.molecules.Notices
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.components.organisms.ReadingAccessibilitySheet
import com.gatuno.designsystem.components.organisms.ReadingControls
import com.gatuno.designsystem.components.organisms.ReadingSheet
import com.gatuno.designsystem.setting.FailedWrite
import com.gatuno.designsystem.setting.SettingWrites

private enum class OpenSheet { Settings, Accessibility }

/**
 * The reader in [content] and its two sheets (`READ-C15`, `READ-C19` to `READ-C21`). [content] gets
 * the action that opens the settings sheet, for the button of the text reader (#478). That sheet
 * opens the one of the accessibility in its place, and closing this one goes back to it.
 *
 * The sheets show [values], which are null until the core told them, and keep no copy. They have the
 * colours of the app, not those of the reading theme, so they are outside the theme of the frame.
 * A sheet has a window of its own, over everything of the app, so it is drawn only while the screen
 * is started: the shell holds a screen under the lock cover back, and the sheet is there again after it.
 */
@Composable
internal fun ReaderSheets(
    values: ReadingValues?,
    writes: SettingWrites,
    onChange: (ReadingChange) -> Unit,
    content: @Composable (onOpenSettings: () -> Unit) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf<OpenSheet?>(null) }
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val shown = open?.takeIf { lifecycle.isAtLeast(Lifecycle.State.STARTED) }
    val onPage = remember { SnackbarHostState() }
    val inSheet = remember { SnackbarHostState() }
    // A sheet covers the notices of the page.
    FailedWrite(writes, stringResource(R.string.reader_settings_save_error), if (open == null) onPage else inSheet)
    Box {
        content { open = OpenSheet.Settings }
        Notices(onPage, Modifier.align(Alignment.BottomCenter).clearOfSystemBars())
    }
    if (values == null) return
    when (shown) {
        OpenSheet.Settings ->
            ReadingSheet(stringResource(R.string.reader_reading_settings_title), inSheet, { open = null }) { close ->
                ReadingControls(values, onChange, { close { open = OpenSheet.Accessibility } })
            }
        OpenSheet.Accessibility ->
            ReadingAccessibilitySheet(values, inSheet, onChange, { open = OpenSheet.Settings })
        null -> Unit
    }
}
