package com.gatuno.app.shell

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.PageHolds
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.Route
import kotlin.coroutines.cancellation.CancellationException

/**
 * The settings list (`SET-C16`, #594) and the sub-page chosen in it. From 840 dp they are side by
 * side, and with none chosen the detail is the default of the app crate (`SET-C17`). Below, the one
 * chosen is the page shown and back returns to the list; with none chosen the list shows.
 */
@Composable
internal fun SettingsListEntry(
    deps: ShellDeps,
    shell: ShellController,
    entry: NavBackStackEntry,
) {
    val route by remember(entry) { chosenPages(entry) }.collectAsState(chosenPage(entry))
    val chosen = route?.let(DestinationCodec::toDestination)
    val pages = rememberNavController()
    val holds = shell.holds.of(entry.id)
    val screens = rememberSettingsScreens(deps, shell, SettingsPages(pages, holds))
    ClearClosedPage(chosen, pages)
    val held = shell.holds.holds(entry.id)
    // Before the pages at every width: what a page does on back comes first, also after a change of width.
    val gesture = backToList(chosen, enabled = chosen != null && !shell.expanded && !held, onBack = shell::back)
    if (shell.expanded) {
        val page = chosen ?: shell.settingsDetail
        // The default page that holds is as good as chosen: it stays when the default or the width changes.
        LaunchedEffect(held, page) { if (held && page != null) choosePage(entry, DestinationCodec.toRoute(page)) }
        ListDetailPanes(
            shell = shell,
            shown = ShownDetail(entry.id, page),
            list = { screens.list(PanePlacement.ListPane(page)) },
            detail = { if (page != null) screens.detail(page, PanePlacement.DetailPane) },
        )
    } else {
        OnePane(chosen, screens, gesture)
    }
}

/** Ends the screen of a page that was closed, as a pop ends the one of an entry. */
@Composable
private fun ClearClosedPage(
    chosen: Destination?,
    pages: NavController,
) {
    var last by remember { mutableStateOf(chosen) }
    LaunchedEffect(chosen) {
        if (last != null && chosen == null) pages.popBackStack(pages.graph.id, inclusive = true)
        last = chosen
    }
}

/** Below 840 dp: [chosen], else the list. During a back [gesture] [chosen] fades and the list shows through. */
@Composable
private fun OnePane(
    chosen: Destination?,
    screens: SettingsScreens,
    gesture: Float?,
) {
    Box(Modifier.fillMaxSize()) {
        if (chosen == null || gesture != null) {
            Box(Modifier.graphicsLayer { alpha = gesture ?: 1f }) { screens.list(PanePlacement.Page) }
        }
        if (chosen != null) {
            Box(Modifier.graphicsLayer { alpha = 1f - (gesture ?: 0f) }) {
                screens.detail(chosen, PanePlacement.Page)
            }
        }
    }
}

/**
 * Takes the system back while [enabled], before the `NavHost` around it, whose gesture would leave
 * for the tab. Answers how far the gesture is, or null while there is none.
 */
@Composable
private fun backToList(
    chosen: Destination?,
    enabled: Boolean,
    onBack: () -> Unit,
): Float? {
    var gesture by remember { mutableStateOf<Float?>(null) }
    // Kept until the page is gone, so the page does not flash between the end of the gesture and that.
    LaunchedEffect(chosen) { if (chosen == null) gesture = null }
    PredictiveBackHandler(enabled) { events ->
        try {
            events.collect { gesture = it.progress }
            onBack()
        } catch (cancelled: CancellationException) {
            gesture = null
            throw cancelled
        }
    }
    return gesture
}

/** The settings list and the page beside it, each drawn where the layout wants it. */
private class SettingsScreens(
    val list: @Composable (PanePlacement) -> Unit,
    val detail: @Composable (Destination, PanePlacement) -> Unit,
)

/** The controller of the page beside the list, and what both hold with. */
@Immutable
private data class SettingsPages(
    val controller: NavHostController,
    val holds: PageHolds,
)

/**
 * Both are movable, so crossing 840 dp keeps what the user left on them, and each has a saved state
 * of its own, which holds the list while only the sub-page shows.
 */
@Composable
private fun rememberSettingsScreens(
    deps: ShellDeps,
    shell: ShellController,
    pages: SettingsPages,
): SettingsScreens {
    val saved = rememberSaveableStateHolder()
    return remember(deps, shell, pages) {
        val hub = deps.registry.screen(Destination.SettingsHub)
        SettingsScreens(
            list =
                movableContentOf { pane ->
                    saved.SaveableStateProvider(LIST_PANE_TAG) {
                        val held = pages.holds
                        hub?.invoke(ScreenContext(deps.core, TabReselected.None, shell, pane, held, deps.relaunch))
                    }
                },
            detail =
                movableContentOf { page, pane ->
                    saved.SaveableStateProvider(
                        DETAIL_PANE_TAG,
                    ) { PaneScreen(deps, shell, PaneSpot(page, pane, pages.holds), pages.controller) }
                },
        )
    }
}

/** What a [PaneScreen] shows, in which pane, and what it holds with. */
@Immutable
internal class PaneSpot(
    val destination: Destination,
    val placement: PanePlacement,
    val holds: PageHolds,
)

/**
 * A screen no entry of the shell's stacks backs: the list beside a sub-page that was pushed, and
 * the detail beside the list. A host with a single entry gives the screen its own ViewModel and
 * saved state, as an entry of a stack does, and no back callback. When the destination of [spot]
 * changes the entry is replaced, so the ViewModel of the screen that left is cleared.
 */
@Composable
internal fun PaneScreen(
    deps: ShellDeps,
    shell: ShellController,
    spot: PaneSpot,
    controller: NavHostController = rememberNavController(),
) {
    val shown by rememberUpdatedState(spot)
    val route = DestinationCodec.toRoute(spot.destination)
    val first = remember { route }
    val context =
        remember(deps, shell) {
            { ScreenContext(deps.core, TabReselected.None, shell, shown.placement, shown.holds, deps.relaunch) }
        }
    val graph: NavGraphBuilder.() -> Unit = remember(context) { { paneScreens(deps, context) } }
    NavHost(
        navController = controller,
        startDestination = first,
        modifier = Modifier.fillMaxSize(),
        enterTransition = { EnterTransition.None },
        exitTransition = { ExitTransition.None },
        builder = graph,
    )
    LaunchedEffect(controller, route) { controller.showOnly(route) }
}

private fun NavGraphBuilder.paneScreens(
    deps: ShellDeps,
    context: () -> ScreenContext,
) = screens { _, route ->
    route
        ?.let(DestinationCodec::toDestination)
        ?.let(deps.registry::screen)
        ?.invoke(context())
}

private fun NavController.showOnly(route: Route) {
    if (currentBackStackEntry?.let(::routeOf) == route) return
    navigate(route) { popUpTo(graph.id) { inclusive = true } }
}
