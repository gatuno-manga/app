package com.gatuno.app.shell

import android.os.Bundle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.Destination

/** The destination the system asked the Activity for, such as a tap on a notification, until the shell opens it. */
@Stable
internal class OpenRequests {
    var asked: Destination? by mutableStateOf(null)
        private set

    fun ask(destination: Destination) {
        asked = destination
    }

    fun take(): Destination? = asked.also { asked = null }

    /**
     * Keeps what was not opened yet for the next Activity: one that waits for the unlock outlives a
     * rotation. The downloads (a notification) and the app lock page (the notice of its choices)
     * are all that is asked for.
     */
    fun save(state: Bundle) {
        state.putBoolean(DOWNLOADS_ASKED, asked == Destination.Library)
        state.putBoolean(APP_LOCK_ASKED, asked == Destination.AppLock)
    }

    /** Asks again for what the Activity before did not open. */
    fun restore(state: Bundle) {
        if (state.getBoolean(DOWNLOADS_ASKED)) ask(Destination.Library)
        if (state.getBoolean(APP_LOCK_ASKED)) ask(Destination.AppLock)
    }

    private companion object {
        const val DOWNLOADS_ASKED = "downloads asked"
        const val APP_LOCK_ASKED = "app lock asked"
    }
}

/** Opens what was asked for, as soon as it is asked. */
@Composable
internal fun OpenRequested(
    shell: ShellController,
    requests: OpenRequests,
) {
    LaunchedEffect(shell, requests.asked) { requests.take()?.let(shell::open) }
}

/**
 * From the downloads back to the tab where the user was when a notification, the settings or the page of
 * a book opened them (#986), as it was left. False when the user came by the tab itself.
 */
internal fun ShellController.returnToTab(): Boolean {
    val tab = stacks.returnTab.intValue
    if (tab == NO_TAB) return false
    stacks.returnTab.intValue = NO_TAB
    stacks.selected.intValue = tab
    return true
}
