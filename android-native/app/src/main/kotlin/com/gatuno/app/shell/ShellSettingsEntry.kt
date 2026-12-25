package com.gatuno.app.shell

import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Modifier
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.Route

/**
 * The settings list (`SET-C16`, #594) and the sub-page chosen in it. From 840 dp they are side by
 * side, and with none chosen the detail is the default of the app crate (`SET-C17`). Below, the one
 * chosen is the page shown, else the list.
 */
@Composable
internal fun SettingsListEntry(
    deps: ShellDeps,
    shell: ShellController,
    entry: NavBackStackEntry,
) {
    val route by remember(entry) { chosenPages(entry) }.collectAsState(chosenPage(entry))
    val chosen = route?.let(DestinationCodec::toDestination)
    val screens = rememberSettingsScreens(deps, shell)
    if (shell.expanded) {
        val page = chosen ?: shell.settingsDetail
        ListDetailPanes(
            shell = shell,
            detailKey = page,
            list = { screens.list(PanePlacement.ListPane(page)) },
            detail = { if (page != null) screens.detail(page, PanePlacement.DetailPane) },
        )
    } else if (chosen != null) {
        screens.detail(chosen, PanePlacement.Page)
    } else {
        screens.list(PanePlacement.Page)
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
): SettingsScreens {
    val saved = rememberSaveableStateHolder()
    return remember(deps, shell) {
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
                    saved.SaveableStateProvider(DETAIL_PANE_TAG) { PaneScreen(deps, shell, page, pane) }
                },
        )
    }
}

/**
 * A screen no entry of the shell's stacks backs: the list beside a sub-page that was pushed, and
 * the detail beside the list. A host with a single entry gives the screen its own ViewModel and
 * saved state, as an entry of a stack does, and no back callback. When [destination] changes the
 * entry is replaced, so the ViewModel of the screen that left is cleared.
 */
@Composable
internal fun PaneScreen(
    deps: ShellDeps,
    shell: ShellController,
    destination: Destination,
    pane: PanePlacement,
) {
    val placement by rememberUpdatedState(pane)
    val controller = rememberNavController()
    val route = DestinationCodec.toRoute(destination)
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
