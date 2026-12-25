package com.gatuno.features.browse

import android.view.accessibility.AccessibilityManager
import androidx.compose.foundation.focusable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.WindowInfo
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first

/**
 * How long a screen reader takes to put its own focus on the first item of a window that is back.
 * A focus that is given before that is lost to it.
 */
private const val READER_SETTLES_MS = 800L

/** The sheets of the books list. The filter sheet is state of the books list object. */
internal enum class BooksSheet { Sort, View, Filters }

/** The control of each sheet, which takes the focus back when its sheet closes (`BOOK-C7`). */
@Stable
internal class SheetOpeners {
    private val requesters = BooksSheet.entries.associateWith { FocusRequester() }

    /** Whether a screen reader explores by touch. */
    var explored by mutableStateOf(false)

    /**
     * Goes on the control that opens [sheet]. A button takes no focus by touch, and the focus is
     * what a screen reader follows, so with one the control is a focus target of its own.
     */
    fun control(sheet: BooksSheet): Modifier {
        val target = Modifier.focusRequester(requesters.getValue(sheet))
        return if (explored) target.focusable() else target
    }

    fun giveBack(sheet: BooksSheet) {
        try {
            requesters.getValue(sheet).requestFocus()
        } catch (_: IllegalStateException) {
            // The control is not on screen, so there is nothing to give the focus to.
        }
    }
}

/**
 * The openers of the sheets. When [shown] goes away, the control that opened it takes the focus
 * back, for a keyboard and for a screen reader. By touch alone nothing is focused.
 */
@Composable
internal fun rememberSheetOpeners(shown: BooksSheet?): SheetOpeners {
    val openers = remember { SheetOpeners() }
    FollowExploration(openers)
    val focusManager = LocalFocusManager.current
    val inputMode = LocalInputModeManager.current
    val window = LocalWindowInfo.current
    var last by rememberSaveable { mutableStateOf<BooksSheet?>(null) }
    LaunchedEffect(shown) {
        val closed = last
        last = shown
        // Else the search field, still focused, would take the focus and the keyboard after the sheet.
        if (shown != null) focusManager.clearFocus()
        val followed = openers.explored || inputMode.inputMode == InputMode.Keyboard
        if (shown == null && closed != null && followed) {
            window.settle(openers)
            openers.giveBack(closed)
        }
    }
    return openers
}

/** Waits until the window of the page is the one in use again, and the screen reader has seen it. */
private suspend fun WindowInfo.settle(openers: SheetOpeners) {
    snapshotFlow { isWindowFocused }.first { it }
    if (openers.explored) delay(READER_SETTLES_MS)
}

@Composable
private fun FollowExploration(openers: SheetOpeners) {
    val context = LocalContext.current
    DisposableEffect(context) {
        val manager = context.getSystemService(AccessibilityManager::class.java)
        val follow = AccessibilityManager.TouchExplorationStateChangeListener { openers.explored = it }
        openers.explored = manager?.isTouchExplorationEnabled == true
        manager?.addTouchExplorationStateChangeListener(follow)
        onDispose { manager?.removeTouchExplorationStateChangeListener(follow) }
    }
}
