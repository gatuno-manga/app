package com.gatuno.app.shell

import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.Guard
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute

/**
 * The removals the contract asks of the shell (#551): the authentication screens of case (b),
 * the signed-in-only destinations of case (c) and the entry that no longer decodes of case (e).
 */
internal class ShellSweeps(
    private val stacks: ShellStacks,
    private val table: DestinationTable,
) {
    /** Case (b): removes sign-in, sign-up and the challenge from every stack. */
    fun closeAuthentication() {
        stacks.all.forEach { controller ->
            stacks.remove(controller) { routeOf(it).let { route -> route.isAuthentication() } }
        }
    }

    /**
     * Case (c): removes every signed-in-only destination from every stack. When the destination
     * shown was one of them, the current tab shows [landing]; a tab that is not shown gets none.
     */
    fun signedOut(landing: Destination) {
        val shown = stacks.shown()
        val removed = stacks.all.flatMapTo(mutableSetOf()) { stacks.remove(it, ::signedInOnly) }
        if (shown == null || shown.id !in removed) return
        stacks.showTabs()
        val current = stacks.current()
        val route = DestinationCodec.toRoute(landing)
        if (stacks.of(current).lastOrNull()?.let(::routeOf) != route) current.navigate(route)
    }

    /** Case (e): drops [entry], whose route does not convert to a destination. */
    fun dropUnconvertible(
        controller: NavHostController,
        entry: NavBackStackEntry,
    ) {
        stacks.remove(controller) { it.id == entry.id }
    }

    private fun signedInOnly(entry: NavBackStackEntry): Boolean =
        routeOf(entry)?.let(DestinationCodec::toDestination)?.let(table::guard) == Guard.SIGNED_IN_ONLY

    private fun Any?.isAuthentication(): Boolean =
        this is SignInRoute || this is SignUpRoute || this is MfaChallengeRoute
}
