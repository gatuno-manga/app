package com.gatuno.features.browse

import android.content.Context
import android.view.accessibility.AccessibilityManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo
import kotlinx.coroutines.flow.first

/** The sheets of the books list. The filter sheet is state of the books list object. */
internal enum class BooksSheet { Sort, View, Filters }

/** The control of each sheet, which takes the focus back when its sheet closes (`BOOK-C7`). */
@Immutable
internal class SheetOpeners {
    private val requesters = BooksSheet.entries.associateWith { FocusRequester() }

    fun of(sheet: BooksSheet): FocusRequester = requesters.getValue(sheet)
}

/**
 * The openers of the sheets. When [shown] goes away, the control that opened it takes the focus
 * back, for a keyboard and for a screen reader, which follows it. By touch alone nothing is
 * focused, because the control would keep the look of it.
 */
@Composable
internal fun rememberSheetOpeners(shown: BooksSheet?): SheetOpeners {
    val openers = remember { SheetOpeners() }
    val focusManager = LocalFocusManager.current
    val inputMode = LocalInputModeManager.current
    val context = LocalContext.current
    val window = LocalWindowInfo.current
    var last by rememberSaveable { mutableStateOf<BooksSheet?>(null) }
    LaunchedEffect(shown) {
        val closed = last
        last = shown
        // Else the search field, still focused, would take the focus and the keyboard after the sheet.
        if (shown != null) focusManager.clearFocus()
        if (shown == null && closed != null) {
            // A screen reader follows the focus only in the window it is in, so not under the sheet.
            snapshotFlow { window.isWindowFocused }.first { it }
            if (inputMode.isFollowed(context)) openers.giveBack(closed)
        }
    }
    return openers
}

private fun SheetOpeners.giveBack(sheet: BooksSheet) {
    try {
        of(sheet).requestFocus()
    } catch (_: IllegalStateException) {
        // The control is not on screen, so there is nothing to give the focus to.
    }
}

/**
 * Whether the focus is followed: by a keyboard, or by a screen reader, for which the window leaves
 * the touch mode, where a button takes no focus.
 */
@OptIn(ExperimentalComposeUiApi::class)
private fun InputModeManager.isFollowed(context: Context): Boolean {
    val service = context.getSystemService(AccessibilityManager::class.java)
    return inputMode == InputMode.Keyboard ||
        (service?.isTouchExplorationEnabled == true && requestInputMode(InputMode.Keyboard))
}
