package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.Standing
import com.gatuno.core.ffi.StartDestination
import kotlinx.coroutines.flow.combine

/**
 * What the shell does when the state of the app crate says so: cases (c) and (d) of #551; and it opens what
 * the system asks for in [requests], which is null while that has to wait.
 */
@Composable
internal fun ShellEffects(
    shell: ShellController,
    state: NavigationState,
    requests: OpenRequests?,
) {
    StartEffects(shell, state.start)
    // Not before the first server is set: there is nothing to show.
    if (requests != null && state.start != StartDestination.WELCOME) OpenRequested(shell, requests)
    val standing = state.standing
    // Case (c): signed out removes signed-in-only destinations, also from a restored stack.
    // The removal runs again each time a stack changes, because a restored stack is set late.
    if (standing is Standing.SignedOut) {
        LaunchedEffect(standing) {
            combine(shell.stacks.all.map { it.currentBackStack }) { }.collect {
                shell.sweeps.signedOut(standing.landing)
            }
        }
    }
}

@Composable
private fun StartEffects(
    shell: ShellController,
    start: StartDestination,
) {
    var started by rememberSaveable { mutableStateOf(false) }
    var startSignIn by rememberSaveable { mutableStateOf<String?>(null) }

    // Case (d): with no saved stack the host starts on the value; sign-in goes above home.
    LaunchedEffect(Unit) {
        if (!started) {
            started = true
            if (start == StartDestination.HOME_WITH_SIGN_IN) startSignIn = shell.pushStartSignIn()
        }
    }
    // Case (d): welcome to home resets every stack. Home with sign-in to home resets nothing.
    LaunchedEffect(start) {
        if (start != StartDestination.WELCOME) shell.finishFirstSetUp()
    }
    // Case (d): the sign-in the start value put on the stack was removed: report it once.
    LaunchedEffect(Unit) {
        shell.stacks.root.currentBackStack.collect {
            val id = startSignIn
            // An empty stack is a restore that has not set its graph yet, not a removal.
            if (id != null && shell.stacks.of(shell.stacks.root).isNotEmpty() && !shell.stacks.rootHolds(id)) {
                startSignIn = null
                shell.reportSignInClosed()
            }
        }
    }
}
