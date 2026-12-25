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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.Lifecycle
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.createGraph
import com.gatuno.app.R
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.StartDestination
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

/** The root host: the tab area, and the destinations mounted outside the tabs. */
@Composable
internal fun ShellNavigation(
    deps: ShellDeps,
    shell: ShellController,
    start: StartDestination,
    offline: Boolean,
) {
    // Read once: a later change of the start value is applied by `finishFirstSetUp`, not by a new graph.
    val welcomeFirst = remember { start == StartDestination.WELCOME }
    val root = EntrySite(shell.stacks.root, tabIndex = null)
    val builder: NavGraphBuilder.() -> Unit = {
        composable(TABS_ROUTE) { TabsScreen(deps, shell, offline) }
        screens { entry, route -> EntryScreen(deps, shell, root, OpenedEntry(entry, route)) }
    }
    val controller = shell.stacks.root
    val graph =
        remember(controller, builder) {
            if (welcomeFirst) {
                controller.createGraph(WelcomeRoute, builder = builder)
            } else {
                controller.createGraph(TABS_ROUTE, builder = builder)
            }
        }
    // One call for both starts: the saved state of every screen is stored under a key made from the
    // place of this call, and a recreation after the first set-up starts on the other value (#817).
    NavHost(controller, graph, Modifier.fillMaxSize())
}

/** The bottom bar below 600 dp, the rail from there; the tab area is the same composition in both. */
@Composable
private fun TabsScreen(
    deps: ShellDeps,
    shell: ShellController,
    offline: Boolean,
) {
    val banner = if (offline) BannerVisibility.Visible else BannerVisibility.Hidden
    val tabs = AppNavState(deps.table.tabs().map { tabOf(it) }, shell.stacks.selected.intValue)
    val area = remember(shell) { movableContentOf { TabArea(deps, shell) } }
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
                        area()
                    }
                }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).tabContent()) { area() }
                OfflineBanner(banner)
                AppBottomNavigationBar(tabs, shell::selectTab)
            }
        }
    }
}

/** Every tab's host stays composed, so its stack and the state of its screens stay alive (`HOME-C14`). */
@Composable
private fun TabArea(
    deps: ShellDeps,
    shell: ShellController,
) {
    Box(Modifier.fillMaxSize()) {
        shell.stacks.tabs.forEachIndexed { index, controller ->
            key(index) {
                val shown = index == shell.stacks.selected.intValue
                val site = EntrySite(controller, index)
                // A hidden tab is only CREATED, so its back callbacks are inactive.
                LifecycleCap(if (shown) Lifecycle.State.RESUMED else Lifecycle.State.CREATED) {
                    NavHost(
                        navController = controller,
                        startDestination = shell.stacks.tabRoots[index],
                        modifier = if (shown) Modifier else Modifier.hidden(),
                    ) {
                        screens { entry, route -> EntryScreen(deps, shell, site, OpenedEntry(entry, route)) }
                    }
                }
            }
        }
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

/** A destination and the "tab reselected" signal its screen reads. */
@Immutable
private class Spot(
    val destination: Destination,
    val signal: TabReselected,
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
    val site = shown.site
    val index = site.tabIndex
    val isTabRoot =
        index != null &&
            shell.stacks
                .of(site.controller)
                .firstOrNull()
                ?.id == shown.entryId
    val signal = if (index != null && isTabRoot) shell.tabSignal(index) else TabReselected.None
    // One composition of the screen, whichever layout draws it: crossing 840 dp moves it, so its
    // saved state, scroll position and focus stay (`SET-C16`).
    val content =
        remember(destination, deps.registry) {
            movableContentOf { context: ScreenContext ->
                val screen = deps.registry.screen(destination)
                if (screen != null) screen(context)
            }
        }
    val settings = destination == Destination.SettingsHub || deps.table.isSettingsDetail(destination)
    if (index != null && shell.expanded && settings) {
        SettingsPanes(deps, shell, Spot(destination, signal), content)
    } else {
        content(ScreenContext(deps.core, signal, shell))
    }
}

/**
 * The settings list beside a sub-page (`SET-C16`, #594). The entry holds the page it is for: the
 * list when it is the hub (the detail is the app crate's default, `SET-C17`), else the sub-page
 * (the list is the hub in a pane of its own). The row of the page shown is the selected one.
 */
@Composable
@Suppress("ContentSlotReused") // `content` is a movable content: one composition, whichever pane holds it
private fun SettingsPanes(
    deps: ShellDeps,
    shell: ShellController,
    spot: Spot,
    content: @Composable (ScreenContext) -> Unit,
) {
    val destination = spot.destination
    val signal = spot.signal
    val isHub = destination == Destination.SettingsHub
    val selected = if (isHub) shell.settingsDetail else destination
    ListDetailPanes(
        shell = shell,
        detailKey = selected,
        list = {
            if (isHub) {
                content(ScreenContext(deps.core, signal, shell, PanePlacement.ListPane(selected)))
            } else {
                PaneScreen(deps, shell, Destination.SettingsHub, PanePlacement.ListPane(selected))
            }
        },
        detail = {
            if (isHub) {
                selected?.let { PaneScreen(deps, shell, it, PanePlacement.DetailPane) }
            } else {
                content(ScreenContext(deps.core, signal, shell, PanePlacement.DetailPane))
            }
        },
    )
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
