package com.gatuno.app.shell

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Mounting
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.SignedInAnswer
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.WelcomeRoute

/**
 * The shell's side of the navigation contract (#551): it keeps the stacks and applies what the app
 * crate answers. It decides nothing about which destination to show: every push comes from an
 * answer of `open` or "signed in", or from the landing the app crate reports for a signed-out
 * user. Back and tab switches stay here and call no navigation command.
 */
internal class ShellController(
    internal val core: Core,
    internal val table: DestinationTable,
    val stacks: ShellStacks,
) : Navigator {
    val sweeps = ShellSweeps(stacks, table)

    /** The pages the user must not leave yet. */
    val holds = ShellHolds()

    /** False while the core refuses every command ("changing server"): events are dropped. */
    var accepting: Boolean = true

    /** True while a cover is shown: back and tab taps do nothing. */
    var covered: Boolean = false

    /** True from 840 dp: the settings pages are drawn as list-detail, and the list holds the sub-page (`SET-R7`). */
    var expanded: Boolean by mutableStateOf(false)

    /** What the settings list shows beside it when no sub-page is chosen (`SET-C17`); the app crate's value. */
    var settingsDetail: Destination? by mutableStateOf(null)

    /** The entry whose detail pane takes the focus next: a row of its list was tapped (#594). */
    var focusDetailOf: String? by mutableStateOf(null)

    /** The signal the root screen of tab [index] reads (`HOME-C15`). */
    fun tabSignal(index: Int): TabReselected = TabReselected(stacks.reselections[index])

    override fun open(destination: Destination) {
        if (!accepting) return
        val answer =
            try {
                core.app().open(destination)
            } catch (_: ErrorCode) {
                return
            }
        show(answer)
    }

    override fun signedIn(returnTo: ReturnTarget?) {
        if (!accepting) return
        val answer =
            try {
                core.app().signedIn(returnTo)
            } catch (_: ErrorCode) {
                return
            }
        sweeps.closeAuthentication()
        if (answer is SignedInAnswer.ReplaceAuthenticationWith) show(answer.destination)
    }

    override fun back() {
        if (!accepting || covered || holds.stops(stacks.shown())) return
        val rootEntries = stacks.of(stacks.root)
        if (rootEntries.size > 1) {
            stacks.root.popBackStack()
        } else if (closeSettingsPage()) {
            return
        } else if (stacks.of(stacks.current()).size > 1) {
            stacks.current().popBackStack()
        } else if (!returnToTab() && stacks.needsFallback(rootEntries)) {
            showFallback()
        }
    }

    /**
     * A tap on tab [index]: switches to it, or, on the selected one, pops it or raises the signal. A
     * page that holds stays as it is behind another tab, and is not popped.
     */
    fun selectTab(index: Int) {
        if (!accepting || covered) return
        stacks.returnTab.intValue = NO_TAB
        if (index != stacks.selected.intValue) {
            stacks.selected.intValue = index
        } else if (stacks.of(stacks.tabs[index]).size > 1) {
            if (!holds.stops(stacks.of(stacks.tabs[index]).last())) stacks.popToRoot(index)
        } else {
            stacks.reselections[index] = stacks.reselections[index] + 1
        }
    }

    /** Case (d): first set-up ended in a running app: every tab starts again at its root. */
    fun finishFirstSetUp() {
        if (stacks.of(stacks.root).none { routeOf(it) is WelcomeRoute }) return
        stacks.root.navigate(TABS_ROUTE) { popUpTo<WelcomeRoute> { inclusive = true } }
        stacks.tabs.indices.forEach(stacks::popToRoot)
        stacks.selected.intValue = 0
    }

    /** Case (d): puts sign-in above home when the start value says so; answers the entry's id. */
    fun pushStartSignIn(): String? {
        stacks.root.navigate(SignInRoute())
        return stacks.of(stacks.root).lastOrNull()?.id
    }

    /** Case (d): tells the app crate the start value's sign-in screen is gone. */
    fun reportSignInClosed() {
        try {
            core.app().signInClosed()
        } catch (_: ErrorCode) {
            // The core refuses every command: there is nothing to report to.
        }
    }

    internal fun show(destination: Destination) {
        val route = DestinationCodec.toRoute(destination)
        val mounting = table.mounting(destination)
        if (staysOnHeldPage(route, mounting)) return
        when (mounting) {
            Mounting.TAB -> showTab(destination)
            Mounting.PUSHED_IN_TAB -> {
                stacks.showTabs()
                if (expanded && table.isSettingsDetail(destination)) {
                    chooseSettingsPage(route)
                } else {
                    stacks.pushInTab(route)
                }
            }
            Mounting.OUTSIDE_TABS -> stacks.showOutsideTabs(route)
        }
    }

    private fun showTab(destination: Destination) {
        val index = table.tabs().indexOfFirst { it::class == destination::class }
        if (index < 0) return
        stacks.showTabs()
        val left = stacks.selected.intValue
        val isDownloads = destination == Destination.Library
        stacks.returnTab.intValue = if (isDownloads && left != index) left else NO_TAB
        stacks.selected.intValue = index
        val route = DestinationCodec.toRoute(destination)
        // The tab may have a page of its own that holds: it shows, and says why it stays.
        if (holds.stops(stacks.of(stacks.tabs[index]).lastOrNull())) return
        if (route != stacks.tabRoots[index]) {
            stacks.popToRoot(index)
            stacks.tabs[index].navigate(route)
        } else if (isDownloads) {
            // Asked for from a page of the tab itself, or while one was left on it.
            stacks.popToRoot(index)
        }
    }
}

/**
 * Pushes [route] on the selected tab, unless that very page is on top of it already: the reader goes
 * back to the page of its book, which is most often the page it was opened from.
 */
private fun ShellStacks.pushInTab(route: Route) {
    if (of(current()).lastOrNull()?.let(::routeOf) != route) current().navigate(route)
}

/**
 * A screen outside the tabs is not opened twice on top of itself. A reader over a reader is another
 * chapter (`READ-C12`), which `launchSingleTop` would put in the place of the one under it, so there
 * only the chapter on top is not opened again: a double tap on Next opens one.
 */
private fun ShellStacks.showOutsideTabs(route: Route) {
    if (route !is ReaderRoute) {
        root.navigate(route) { launchSingleTop = true }
        return
    }
    val top = of(root).lastOrNull()?.let(::routeOf) as? ReaderRoute
    if (top?.chapterId != route.chapterId) root.navigate(route)
}
