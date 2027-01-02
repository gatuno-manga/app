package com.gatuno.app.shell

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
