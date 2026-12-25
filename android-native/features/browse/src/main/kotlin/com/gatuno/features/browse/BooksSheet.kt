package com.gatuno.features.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusRequester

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
 * back. That is for a keyboard; a screen reader goes back to it with the window.
 */
@Composable
internal fun rememberSheetOpeners(shown: BooksSheet?): SheetOpeners {
    val openers = remember { SheetOpeners() }
    var last by rememberSaveable { mutableStateOf<BooksSheet?>(null) }
    LaunchedEffect(shown) {
        val closed = last
        last = shown
        if (shown == null && closed != null) openers.giveBack(closed)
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
