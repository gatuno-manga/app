package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.stream.globalState
import com.gatuno.core.stream.navigationState
import com.gatuno.featureapi.AppRelaunch
import com.gatuno.featureapi.FeatureRegistry
import kotlinx.coroutines.flow.Flow

/**
 * What fills the cover slot. [locked] is the lock cover of `app-lock` (`FeatureSlot.LockCover`);
 * [changingServer] is the blocking screen of #573. A slot with nothing yet shows an empty,
 * opaque surface, so the stack underneath is never visible or reachable.
 */
@Immutable
internal class ShellCovers(
    val locked: (@Composable () -> Unit)? = null,
    val changingServer: (@Composable () -> Unit)? = null,
)

/**
 * What the shell reads: the `Core`, the screens of the features, the destination table of the app
 * crate and the navigation state (#551) and the global state (#571) it watches.
 *
 * [gate] holds the app back until the cover takes the last return into account, and tells the navigation
 * state in place of [navigation]; without one the shell waits for nothing. [requests] is what the system
 * asked the app to open, such as a tap on a notification.
 */
@Immutable
internal data class ShellDeps(
    val core: Core,
    val registry: FeatureRegistry,
    val table: DestinationTable = RustDestinationTable,
    val navigation: Flow<NavigationState> = core.app().navigationState(),
    val globalState: Flow<GlobalState> = core.app().globalState(),
    val gate: ReturnGate? = null,
    val requests: OpenRequests? = null,
    val relaunch: AppRelaunch = AppRelaunch.None,
)

/**
 * How the shell is started.
 *
 * @property covers what the cover slot shows.
 * @property dropSavedNavigation the one entry that discards the saved navigation state before the
 * first screen is composed. It is one-shot: #573 passes true only for the start that follows a
 * recovery, never for a later recreation, or every recreation would lose the stacks.
 * @property onReady hands the controller to a test, which has no other way to put a saved route
 * on a stack.
 */
@Immutable
internal class ShellOptions(
    val covers: ShellCovers = ShellCovers(),
    val dropSavedNavigation: Boolean = false,
    val onReady: (ShellController) -> Unit = {},
)
