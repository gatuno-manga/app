package com.gatuno.app.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.LocalSaveableStateRegistry
import androidx.compose.runtime.saveable.SaveableStateRegistry
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Modifier
import androidx.lifecycle.Lifecycle
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ServerChange
import com.gatuno.featureapi.route.DestinationCodec

/**
 * The host of the app (#398): the navigation host that applies the answers of the app crate, the
 * tabs (a bar below 600 dp, a rail from there), and the global cover slot.
 *
 * - The decisions come from the app crate through [ShellDeps.navigation]; the shell keeps the
 *   stacks.
 * - While the core refuses ("changing server"), no `NavHost` is in composition, because a screen's
 *   ViewModel would throw the refusal in its constructor; events are dropped, and the cover
 *   is all that shows.
 * - While [Cover.LOCKED], the stacks stay composed underneath, back is swallowed, focus and the
 *   keyboard are dropped and the content is out of focus and out of semantics.
 */
@Composable
internal fun ShellHost(
    deps: ShellDeps,
    modifier: Modifier = Modifier,
    options: ShellOptions = ShellOptions(),
) {
    val state by deps.navigation.collectAsState(initial = null)
    DiscardingSavedState(options.dropSavedNavigation) {
        state?.let { Shell(deps, options, it, modifier) }
    }
}

@Composable
private fun Shell(
    deps: ShellDeps,
    options: ShellOptions,
    state: NavigationState,
    modifier: Modifier = Modifier,
) {
    val shell = rememberShellController(deps)
    val changing = state.serverChange == ServerChange.CHANGING
    val covered = changing || state.cover == Cover.LOCKED
    options.onReady(shell)
    shell.accepting = !changing
    shell.covered = covered

    // Back is swallowed at the top of the tree while a cover is shown. The hosts below also run
    // under a capped lifecycle, so a screen composed under the cover later has no active callback.
    BackHandler(enabled = covered) {}

    Box(modifier.fillMaxSize()) {
        if (!changing) {
            // Only while the hosts are composed: the NavControllers have no graph otherwise.
            ShellEffects(shell, state)
            LifecycleCap(if (covered) Lifecycle.State.CREATED else Lifecycle.State.RESUMED) {
                Box(Modifier.fillMaxSize().then(if (covered) Modifier.hiddenFromUser() else Modifier)) {
                    ShellNavigation(deps, shell, state.start)
                }
            }
        }
        if (covered) {
            CoverSlot(if (changing) options.covers.changingServer else options.covers.locked)
        }
    }
}

@Composable
private fun rememberShellController(deps: ShellDeps): ShellController {
    val tabRoots = remember(deps.table) { deps.table.tabs().map(DestinationCodec::toRoute) }
    val root = rememberNavController()
    val tabs = tabRoots.indices.map { index -> key(index) { rememberNavController() } }
    val selected = rememberSaveable { mutableIntStateOf(0) }
    val reselections = remember { SnapshotStateList<Int>().apply { repeat(tabRoots.size) { add(0) } } }
    return remember(deps, root, tabs) {
        ShellController(deps.core, deps.table, ShellStacks(root, tabs, tabRoots, selected, reselections))
    }
}

/**
 * With [discard], nothing saved is restored below: every `rememberSaveable` and every
 * `NavController` starts fresh, while what is saved from now on is saved as usual.
 */
@Composable
private fun DiscardingSavedState(
    discard: Boolean,
    content: @Composable () -> Unit,
) {
    val registry = LocalSaveableStateRegistry.current
    if (!discard || registry == null) {
        content()
        return
    }
    val forgetting =
        remember(registry) {
            object : SaveableStateRegistry by registry {
                override fun consumeRestored(key: String): Any? = null
            }
        }
    CompositionLocalProvider(LocalSaveableStateRegistry provides forgetting, content = content)
}
