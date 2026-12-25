package com.gatuno.app.shell

import androidx.compose.runtime.mutableStateMapOf
import androidx.navigation.NavBackStackEntry
import com.gatuno.core.ffi.Mounting
import com.gatuno.featureapi.PageHolds
import com.gatuno.featureapi.route.Route

/**
 * The pages that hold the ways out of them (#866), by the entry they are drawn for: every tab stays
 * composed, so each can have one. The shell asks before a request of the user takes an entry away or
 * covers it. The sweeps and the first set-up never ask, so no page outlives its session.
 */
internal class ShellHolds {
    private val held = mutableStateMapOf<String, List<Hold>>()

    /** What the screens drawn for the entry [entryId] hold with. */
    fun of(entryId: String): PageHolds = EntryHolds(this, entryId)

    fun holds(entryId: String): Boolean = entryId in held

    /** Whether a page of [entry] holds; if so it is told, and says why. */
    fun stops(entry: NavBackStackEntry?): Boolean {
        val hold = held[entry?.id]?.last() ?: return false
        hold.onLeave()
        return true
    }

    private fun add(
        entryId: String,
        hold: Hold,
    ) {
        held[entryId] = held[entryId].orEmpty() + hold
    }

    private fun remove(
        entryId: String,
        hold: Hold,
    ) {
        val left = held[entryId].orEmpty() - hold
        if (left.isEmpty()) held.remove(entryId) else held[entryId] = left
    }

    /** Not a data class: two pages may hold with the same function. */
    private class Hold(
        val onLeave: () -> Unit,
    )

    /** Equal for the same entry, so a page drawn in another layout keeps its hold. */
    private data class EntryHolds(
        val all: ShellHolds,
        val entryId: String,
    ) : PageHolds {
        override fun hold(onLeave: () -> Unit): () -> Unit {
            val hold = Hold(onLeave)
            all.add(entryId, hold)
            return { all.remove(entryId, hold) }
        }
    }
}

/**
 * Whether the page shown holds and [route] would cover or replace it; a tab beside it does neither.
 * The page says why, unless [route] is what it shows already.
 */
internal fun ShellController.staysOnHeldPage(
    route: Route,
    mounting: Mounting,
): Boolean {
    val shown = stacks.shown()
    if (shown == null || !holds.holds(shown.id)) return false
    val besideIt = mounting == Mounting.TAB && !stacks.isAboveTabs(shown)
    return !besideIt && (routeOf(shown) == route || holds.stops(shown))
}
