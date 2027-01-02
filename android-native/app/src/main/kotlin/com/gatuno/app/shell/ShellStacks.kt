package com.gatuno.app.shell

import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavGraph
import androidx.navigation.NavHostController
import androidx.navigation.compose.ComposeNavigator
import androidx.navigation.get
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.WelcomeRoute

/** The route of the root entry that holds the tab area; it is not a destination of the app crate. */
internal const val TABS_ROUTE = "shell/tabs"

/** No tab to go back to. */
internal const val NO_TAB = -1

/**
 * The stacks of the shell: the root `NavController`, which holds the tab area and the
 * destinations mounted outside the tabs, and one per tab, plus the selected tab, the "tab
 * reselected" counters and, in [returnTab], the tab that Back returns to from the downloads (#986).
 * The stacks are those of navigation-compose.
 */
internal data class ShellStacks(
    val root: NavHostController,
    val tabs: List<NavHostController>,
    val tabRoots: List<Route>,
    val selected: MutableIntState,
    val reselections: SnapshotStateList<Int>,
    val returnTab: MutableIntState = mutableIntStateOf(NO_TAB),
) {
    val all: List<NavHostController> get() = listOf(root) + tabs

    /** False under the lock cover: no `NavHost` is composed, which would end the entries [remove] takes. */
    var hosted: Boolean = true

    /** The entries of [controller] without the graph entries, bottom first. */
    fun of(controller: NavHostController): List<NavBackStackEntry> =
        controller.currentBackStack.value.filter { it.destination !is NavGraph }

    /** Whether the root still holds the entry [id]. */
    fun rootHolds(id: String): Boolean = of(root).any { it.id == id }

    /**
     * Whether a back request now has nothing to pop and the screen shown is not the root of a tab
     * (`READ-R4`): the only entry of the root is a destination outside the tabs. The welcome
     * screen is the first screen of the app and has no fallback to go to: back leaves the app.
     */
    fun needsFallback(rootEntries: List<NavBackStackEntry>): Boolean {
        val only = rootEntries.filter { it.destination !is NavGraph }.singleOrNull() ?: return false
        return only.destination.route != TABS_ROUTE && routeOf(only) !is WelcomeRoute
    }

    /** The stack of the tab that is selected. */
    fun current(): NavHostController = tabs[selected.intValue]

    /** The entry the user is looking at: the top of the root outside the tabs, else of the selected tab. */
    fun shown(): NavBackStackEntry? {
        val top = of(root).lastOrNull()
        return if (top != null && isAboveTabs(top)) top else of(current()).lastOrNull()
    }

    /** Whether [entry] sits on the root, outside the tabs. */
    fun isAboveTabs(entry: NavBackStackEntry): Boolean = rootHolds(entry.id) && entry.destination.route != TABS_ROUTE

    /** Pops the root down to the tab area, so a destination of a tab can be shown. */
    fun showTabs() {
        root.popBackStack(TABS_ROUTE, inclusive = false)
    }

    fun popToRoot(index: Int) {
        val controller = tabs[index]
        repeat((of(controller).size - 1).coerceAtLeast(0)) { controller.popBackStack() }
    }

    /**
     * Removes the entries of [controller] that [doomed] picks, never its first, and answers their
     * ids. Navigation-compose can only pop from the top, so it pops down to the first one and pushes
     * the survivors again: a survivor above a removed entry is rebuilt from the route it was opened
     * with, and its ViewModel state with it.
     */
    fun remove(
        controller: NavHostController,
        doomed: (NavBackStackEntry) -> Boolean,
    ): Set<String> {
        val entries = of(controller)
        val gone = entries.drop(1).filter(doomed)
        if (gone.isEmpty()) return emptySet()
        val first = entries.indexOf(gone.first())
        val popped = entries.drop(first)
        val survivors = popped.filterNot { it in gone }.mapNotNull(::routeOf)
        repeat(popped.size) { controller.popBackStack() }
        if (!hosted) popped.forEach(controller.navigatorProvider[ComposeNavigator::class]::onTransitionComplete)
        survivors.forEach { controller.navigate(it) }
        return gone.mapTo(mutableSetOf()) { it.id }
    }
}
