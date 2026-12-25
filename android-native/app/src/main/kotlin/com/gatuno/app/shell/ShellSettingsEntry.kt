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
    val screens = rememberSettingsScreens(deps, shell, pages)
    ClearClosedPage(chosen, pages)
    if (shell.expanded) {
        val page = chosen ?: shell.settingsDetail
        ListDetailPanes(
            shell = shell,
            shown = ShownDetail(entry.id, page),
            list = { screens.list(PanePlacement.ListPane(page)) },
            detail = { if (page != null) screens.detail(page, PanePlacement.DetailPane) },
        )
    } else {
        OnePane(chosen, screens, shell::back)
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

/** Below 840 dp: [chosen], else the list. During a back gesture [chosen] fades and the list shows through. */
@Composable
private fun OnePane(
    chosen: Destination?,
    screens: SettingsScreens,
    onBack: () -> Unit,
) {
    var gesture by remember { mutableStateOf<Float?>(null) }
    // Kept until the page is gone, so the page does not flash between the end of the gesture and that.
    LaunchedEffect(chosen) { if (chosen == null) gesture = null }
    if (chosen != null) BackToList(onProgress = { gesture = it }, onBack = onBack)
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

/** Takes the system back before the `NavHost` around it, whose gesture would leave for the tab. */
@Composable
private fun BackToList(
    onProgress: (Float?) -> Unit,
    onBack: () -> Unit,
) {
    PredictiveBackHandler { events ->
        try {
            events.collect { onProgress(it.progress) }
            onBack()
        } catch (cancelled: CancellationException) {
            onProgress(null)
            throw cancelled
        }
    }
}

/** The settings list and the page beside it, each drawn where the layout wants it. */
private class SettingsScreens(
    val list: @Composable (PanePlacement) -> Unit,
    val detail: @Composable (Destination, PanePlacement) -> Unit,
)

/**
 * Both are movable, so crossing 840 dp keeps what the user left on them, and each has a saved state
 * of its own, which holds the list while only the sub-page shows.
 */
@Composable
private fun rememberSettingsScreens(
    deps: ShellDeps,
    shell: ShellController,
    pages: NavHostController,
): SettingsScreens {
    val saved = rememberSaveableStateHolder()
    return remember(deps, shell, pages) {
        val hub = deps.registry.screen(Destination.SettingsHub)
        SettingsScreens(
            list =
                movableContentOf { pane ->
                    saved.SaveableStateProvider(LIST_PANE_TAG) {
                        hub?.invoke(ScreenContext(deps.core, TabReselected.None, shell, pane))
                    }
                },
            detail =
                movableContentOf { page, pane ->
                    saved.SaveableStateProvider(
                        DETAIL_PANE_TAG,
                    ) { PaneScreen(deps, shell, PaneSpot(page, pane), pages) }
                },
        )
    }
}

/** What a [PaneScreen] shows, and in which pane. */
@Immutable
internal class PaneSpot(
    val destination: Destination,
    val placement: PanePlacement,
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
    val placement by rememberUpdatedState(spot.placement)
    val route = DestinationCodec.toRoute(spot.destination)
    val first = remember { route }
    val context = remember(deps, shell) { { ScreenContext(deps.core, TabReselected.None, shell, placement) } }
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
