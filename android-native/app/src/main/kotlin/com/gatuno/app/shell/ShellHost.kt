package com.gatuno.app.shell

import android.util.Log
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.navigation.NavGraph
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import com.gatuno.app.R
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ServerChange
import com.gatuno.designsystem.error.errorMessage
import com.gatuno.designsystem.theme.GatunoSizes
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
 * - The offline banner follows the global state of the app crate (#571) and nothing else; while it
 *   reports a fatal error, the error screen covers the stack as a cover does.
 * - While [Cover.LOCKED], no screen is in composition either, so there is none to see, focus, read or
 *   tap, and no dialog, sheet or menu of one, which would be a window above the cover (#431). The
 *   stacks, their ViewModels and the saved state of the screens are kept, as over a rotation; back
 *   is swallowed.
 */
@Composable
internal fun ShellHost(
    deps: ShellDeps,
    modifier: Modifier = Modifier,
    options: ShellOptions = ShellOptions(),
) {
    val gate = deps.gate
    val state = if (gate == null) deps.navigation.collectAsState(initial = null).value else gate.navigation
    // Until the first value nothing is offline and nothing is fatal.
    val global by deps.globalState.collectAsState(initial = null)
    DiscardingSavedState(options.dropSavedNavigation) {
        state?.let { Shell(deps, options, it, global, modifier) }
    }
    gate?.ShowWhenApplied()
}

@Composable
private fun Shell(
    deps: ShellDeps,
    options: ShellOptions,
    state: NavigationState,
    global: GlobalState?,
    modifier: Modifier = Modifier,
) {
    val shell = rememberShellController(deps)
    val changing = state.serverChange == ServerChange.CHANGING
    val fatal = global?.fatal
    val locked = state.cover == Cover.LOCKED || deps.gate?.settled == false
    val covered = changing || locked || fatal != null
    options.onReady(shell)
    shell.accepting = !changing
    shell.covered = covered
    shell.stacks.hosted = !locked

    // Only the fatal error screen is shown alone: the user must be able to leave the app.
    val fatalAlone = fatal != null && !changing && !locked
    ShellBack(shell, covered, fatalAlone)

    BoxWithConstraints(modifier.fillMaxSize()) {
        shell.expanded = maxWidth >= GatunoSizes.breakpointExpanded
        shell.settingsDetail = global?.settingsDetail
        if (!changing) {
            // Only while the hosts are composed: the NavControllers have no graph otherwise.
            val offline = global?.connection == Connection.OFFLINE
            val graph = rememberShellGraph(deps, shell, state.start, offline)
            ShellEffects(shell, state, deps.requests.takeUnless { covered })
            val saved = rememberSaveableStateHolder()
            // Composed only while the app is not locked; what the screens saved waits for the unlock.
            if (!locked) saved.SaveableStateProvider(SCREENS_KEY) { StacksLayer(shell, graph, covered) }
        }
        if (covered) CoverLayer(options.covers, deps.gate, state, fatal)
    }
}

/** The stacks, under a lifecycle that stops at CREATED while a cover is shown. */
@Composable
private fun StacksLayer(
    shell: ShellController,
    graph: NavGraph,
    covered: Boolean,
) {
    LifecycleCap(if (covered) Lifecycle.State.CREATED else Lifecycle.State.RESUMED) {
        Box(Modifier.fillMaxSize().then(if (covered) Modifier.hiddenFromUser() else Modifier)) {
            // One call for both starts: the saved state of every screen is stored under a key made from the
            // place of this call, and a recreation after the first set-up starts on the other value (#817).
            NavHost(shell.stacks.root, graph, Modifier.fillMaxSize())
        }
    }
}

@Composable
private fun rememberShellController(deps: ShellDeps): ShellController {
    val tabRoots = remember(deps.table) { deps.table.tabs().map(DestinationCodec::toRoute) }
    val root = rememberNavController()
    val tabs = tabRoots.indices.map { index -> key(index) { rememberNavController() } }
    val selected = rememberSaveable { mutableIntStateOf(0) }
    val returnTab = rememberSaveable { mutableIntStateOf(NO_TAB) }
    val reselections = remember { SnapshotStateList<Int>().apply { repeat(tabRoots.size) { add(0) } } }
    return remember(deps, root, tabs) {
        val stacks = ShellStacks(root, tabs, tabRoots, selected, reselections, returnTab)
        ShellController(deps.core, deps.table, stacks)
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

/** The screen of the fatal error state: the string of its code, never the code. */
@Composable
private fun FatalErrorScreen(code: ErrorCode) {
    ShellErrorScreen(
        title = stringResource(R.string.app_shell_fatal_title),
        message = errorMessage(code),
    )
}

/** The lock and the server change come before the fatal error: they hide the app first. */
@Composable
private fun CoverLayer(
    covers: ShellCovers,
    gate: ReturnGate?,
    state: NavigationState,
    fatal: ErrorCode?,
) {
    when {
        state.serverChange == ServerChange.CHANGING -> CoverSlot(covers.changingServer)
        state.cover == Cover.LOCKED -> CoverSlot(covers.locked)
        // The core has not said yet whether the last return locks: nothing, and the cover when that takes long.
        gate?.settled == false -> CoverSlot(covers.locked.takeIf { gate.waitedOut })
        fatal != null -> CoverSlot { FatalErrorScreen(fatal) }
    }
}

/**
 * Back is swallowed at the top of the tree while a cover is shown, except for the fatal error
 * screen alone: there Back leaves the app, so the user is never trapped. The hosts below also run
 * under a capped lifecycle, so a screen composed under the cover later has no active callback.
 * Otherwise a back with nothing to pop shows the fallback of the app crate (`READ-R4`): one rule
 * for every screen, whether the request comes from its arrow or from the system. When the app crate
 * cannot name it, Back leaves the app.
 */
@Composable
private fun ShellBack(
    shell: ShellController,
    covered: Boolean,
    fatalAlone: Boolean,
) {
    val activity = LocalActivity.current
    BackHandler(enabled = covered && !fatalAlone) {}
    // The hosts below come first while they have a page to pop.
    BackHandler(enabled = !covered && shell.stacks.returnTab.intValue != NO_TAB) { shell.returnToTab() }
    val rootStack by shell.stacks.root.currentBackStack
        .collectAsState()
    BackHandler(enabled = !covered && shell.stacks.needsFallback(rootStack)) {
        if (!shell.showFallback()) {
            Log.w(LOG_TAG, "the pop fallback is unavailable; leaving the app")
            activity?.finish()
        }
    }
}

private const val LOG_TAG = "ShellBack"
private const val SCREENS_KEY = "screens"
