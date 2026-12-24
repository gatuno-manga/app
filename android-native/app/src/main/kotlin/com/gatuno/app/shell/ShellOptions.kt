package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.stream.navigationState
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
 * crate and the navigation state it watches (#551).
 */
@Immutable
internal data class ShellDeps(
    val core: Core,
    val registry: FeatureRegistry,
    val table: DestinationTable = RustDestinationTable,
    val navigation: Flow<NavigationState> = core.app().navigationState(),
)

/**
 * How the shell is started.
 *
 * @property covers what the cover slot shows.
 * @property dropSavedNavigation the one entry that discards the saved navigation state before the
 * first screen is composed: #573 passes true after a recovery.
 * @property onReady hands the controller to a test, which has no other way to put a saved route
 * on a stack.
 */
@Immutable
internal class ShellOptions(
    val covers: ShellCovers = ShellCovers(),
    val dropSavedNavigation: Boolean = false,
    val onReady: (ShellController) -> Unit = {},
)
