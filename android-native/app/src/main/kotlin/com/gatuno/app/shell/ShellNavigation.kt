package com.gatuno.app.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavGraph
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.createGraph
import com.gatuno.app.R
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.StartDestination
import com.gatuno.designsystem.book.CoverTransitionLayout
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.OfflineBanner
import com.gatuno.designsystem.components.organisms.AppBottomNavigationBar
import com.gatuno.designsystem.components.organisms.AppNavigationRail
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.WelcomeRoute

/**
 * Gives every stack its graph and answers the one of the root: the tab area, and the destinations
 * mounted outside the tabs. It is apart from the hosts, because
 * under the lock cover no host is composed (#431): the stacks are there all the same, so they are
 * restored, saved for the next Activity and swept.
 */
@Composable
internal fun rememberShellGraph(
    deps: ShellDeps,
    shell: ShellController,
    start: StartDestination,
    offline: Boolean,
): NavGraph {
    // Read once: a later change of the start value is applied by `finishFirstSetUp`, not by a new graph.
    val welcomeFirst = remember { start == StartDestination.WELCOME }
    val root = EntrySite(shell.stacks.root, tabIndex = null)
    val tabs = rememberTabGraphs(deps, shell)
    val offlineNow by rememberUpdatedState(offline)
    val builder: NavGraphBuilder.() -> Unit = {
        composable(TABS_ROUTE) { TabsScreen(deps, shell, tabs, offlineNow) }
        screens { entry, route -> EntryScreen(deps, shell, root, OpenedEntry(entry, route)) }
    }
    val controller = shell.stacks.root
    return remember(controller, tabs) {
        controller.setViewModelStore(tabs.owner.viewModelStore)
        val graph =
            if (welcomeFirst) {
                controller.createGraph(WelcomeRoute, builder = builder)
            } else {
                controller.createGraph(TABS_ROUTE, builder = builder)
            }
        graph.also { controller.graph = it }
    }
}

/** The graph of each tab, set on its controller, and the owner of the ViewModels of the tabs' screens. */
@Immutable
private class TabGraphs(
    val owner: ViewModelStoreOwner,
    val graphs: List<NavGraph>,
)

/**
 * Gives every tab its graph here, not where the tab area is drawn: under a screen outside the tabs
 * that area is not composed, and a restored `NavController` with no graph has no stack. It would save
 * nothing for the next Activity (#884), and a sweep would find nothing to remove. No screen of a tab
 * is composed for it.
 *
 * The ViewModels belong to the owner around the root host, because the store of a controller cannot
 * change after its graph is set, and the one of the [TABS_ROUTE] entry is not there yet.
 */
@Composable
private fun rememberTabGraphs(
    deps: ShellDeps,
    shell: ShellController,
): TabGraphs {
    val owner = checkNotNull(LocalViewModelStoreOwner.current) { "the shell needs a ViewModelStoreOwner" }
    return remember(deps, shell, owner) {
        val graphs =
            shell.stacks.tabs.mapIndexed { index, controller ->
                val site = EntrySite(controller, index)
                controller.setViewModelStore(owner.viewModelStore)
                controller
                    .createGraph(startDestination = shell.stacks.tabRoots[index]) {
                        screens { entry, route -> EntryScreen(deps, shell, site, OpenedEntry(entry, route)) }
                    }.also { controller.graph = it }
            }
        TabGraphs(owner, graphs)
    }
}

/** The bottom bar below 600 dp, the rail from there; the tab area is the same composition in both. */
@Composable
private fun TabsScreen(
    deps: ShellDeps,
    shell: ShellController,
    graphs: TabGraphs,
    offline: Boolean,
) {
    val banner = if (offline) BannerVisibility.Visible else BannerVisibility.Hidden
    val tabs = AppNavState(deps.table.tabs().map { tabOf(it) }, shell.stacks.selected.intValue)
    val area = remember(deps, shell) { movableContentOf { foot: WindowInsets -> TabArea(deps, shell, graphs, foot) } }
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        if (maxWidth >= GatunoSizes.breakpointMedium) {
            Row(Modifier.fillMaxSize()) {
                AppNavigationRail(tabs, shell::selectTab)
                Column(Modifier.weight(1f).tabContent()) {
                    // The banner is the first item of the column: it clears the status bar and a
                    // cutout itself, and the screens below no longer see that inset.
                    val top = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.End)
                    OfflineBanner(banner, if (offline) Modifier.windowInsetsPadding(top) else Modifier)
                    Box(Modifier.weight(1f).then(if (offline) Modifier.consumeWindowInsets(top) else Modifier)) {
                        area(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                    }
                }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).tabContent()) { area(WindowInsets(0)) }
                OfflineBanner(banner)
                AppBottomNavigationBar(tabs, shell::selectTab)
            }
        }
    }
}

/**
 * Every tab's host stays composed, so its stack and the state of its screens stay alive (`HOME-C14`).
 * What is said over whichever tab is shown keeps clear of [foot].
 */
@Composable
private fun TabArea(
    deps: ShellDeps,
    shell: ShellController,
    graphs: TabGraphs,
    foot: WindowInsets,
) {
    Box(Modifier.fillMaxSize()) {
        shell.stacks.tabs.forEachIndexed { index, controller ->
            key(index) {
                val shown = index == shell.stacks.selected.intValue
                // A hidden tab is only CREATED, so its back callbacks are inactive.
                LifecycleCap(if (shown) Lifecycle.State.RESUMED else Lifecycle.State.CREATED) {
                    CompositionLocalProvider(LocalViewModelStoreOwner provides graphs.owner) {
                        CoverTransitionLayout(if (shown) Modifier else Modifier.hidden()) {
                            NavHost(controller, graphs.graphs[index])
                        }
                    }
                }
            }
        }
        TabNotice(deps, foot)
    }
}

/**
 * What the bar or the rail stands beside, read as one group: without it a screen reader goes by
 * position alone and reads the rail between two rows of the screen.
 */
private fun Modifier.tabContent(): Modifier = semantics { isTraversalGroup = true }.testTag(TAB_CONTENT_TAG)

/** Test tag of what the bar or the rail stands beside. */
internal const val TAB_CONTENT_TAG = "shell-tab-content"

/** The stack an entry sits on: the root, or tab [tabIndex]. */
@Immutable
internal class EntrySite(
    val controller: NavHostController,
    val tabIndex: Int?,
)

/** The screen of an entry: where its stack is, its id and the destination it shows. */
@Immutable
private class ShownScreen(
    val site: EntrySite,
    val entryId: String,
    val destination: Destination,
)

/** An entry and the route it was opened with. */
@Immutable
internal class OpenedEntry(
    val entry: NavBackStackEntry,
    val route: Route?,
)

@Composable
private fun EntryScreen(
    deps: ShellDeps,
    shell: ShellController,
    site: EntrySite,
    opened: OpenedEntry,
) {
    when (val destination = opened.route?.let(DestinationCodec::toDestination)) {
        // The shell draws it itself: no feature owns the error destination.
        Destination.Failure -> ErrorDestination(shell)
        // Case (e): a saved entry that no longer decodes is dropped; the tab shows what is under it.
        null -> LaunchedEffect(opened.entry.id) { shell.sweeps.dropUnconvertible(site.controller, opened.entry) }
        Destination.SettingsHub -> SettingsListEntry(deps, shell, opened.entry)
        else -> DestinationScreen(deps, shell, ShownScreen(site, opened.entry.id, destination))
    }
}

@Composable
private fun DestinationScreen(
    deps: ShellDeps,
    shell: ShellController,
    shown: ShownScreen,
) {
    val destination = shown.destination
    val signal = signalOf(shell, shown)
    val saved = rememberSaveableStateHolder() // the list, while the window is too narrow for it
    val content = rememberMovableScreen(deps, destination)
    val holds = shell.holds.of(shown.entryId)
    if (shown.site.tabIndex != null && shell.expanded && deps.table.isSettingsDetail(destination)) {
        // A sub-page with an entry of its own: it was pushed below 840 dp.
        ListDetailPanes(
            shell = shell,
            shown = ShownDetail(shown.entryId, destination),
            list = {
                saved.SaveableStateProvider(LIST_PANE_TAG) {
                    PaneScreen(
                        deps,
                        shell,
                        PaneSpot(Destination.SettingsHub, PanePlacement.ListPane(destination), holds),
                    )
                }
            },
            detail = { content(ScreenContext(deps.core, signal, shell, PanePlacement.DetailPane, holds)) },
        )
    } else {
        content(ScreenContext(deps.core, signal, shell, holds = holds))
    }
}

/**
 * One composition of the screen, whichever layout draws it: crossing 840 dp moves it, so its saved
 * state, scroll position and focus stay (`SET-C16`).
 */
@Composable
private fun rememberMovableScreen(
    deps: ShellDeps,
    destination: Destination,
): @Composable (ScreenContext) -> Unit =
    remember(destination, deps.registry) {
        movableContentOf { context: ScreenContext ->
            val screen = deps.registry.screen(destination)
            if (screen != null) screen(context)
        }
    }

/** The "tab reselected" signal of [shown] when it is the root of its tab, else none. */
private fun signalOf(
    shell: ShellController,
    shown: ShownScreen,
): TabReselected {
    val index = shown.site.tabIndex ?: return TabReselected.None
    val root = shell.stacks.of(shown.site.controller).firstOrNull()
    return if (root?.id == shown.entryId) shell.tabSignal(index) else TabReselected.None
}

/** `HOME-C18`: the arrow asks for back, the button opens home; the shell's rules apply to both. */
@Composable
private fun ErrorDestination(shell: ShellController) {
    ShellErrorScreen(
        title = stringResource(R.string.app_shell_error_title),
        message = stringResource(R.string.app_shell_error_message),
        onBack = shell::back,
        onHome = { shell.open(Destination.Home) },
    )
}
