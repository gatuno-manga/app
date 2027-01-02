package com.gatuno.app.trust

import android.content.Context
import androidx.core.content.edit

/** The most times the app ends its own process within [BUDGET_MILLIS]. */
internal const val BUDGET_RESTARTS = 3

internal const val BUDGET_MILLIS = 10 * 60 * 1_000L

private const val SPENT = "spent"

/**
 * The limit of the restarts for a changed CA store (#924), kept across processes: a store that
 * answered differently each time would otherwise end every process it starts. Past it the change
 * counts from the next start the system or the user makes.
 */
internal class RestartBudget(
    private val context: Context,
    private val clock: () -> Long = System::currentTimeMillis,
) {
    private val preferences by lazy { context.getSharedPreferences("trust-restarts", Context.MODE_PRIVATE) }

    fun left(): Boolean = recent().size < BUDGET_RESTARTS

    /** Records one, and returns when it is on disk: the process ends right after. */
    fun spend() = preferences.edit(commit = true) { putStringSet(SPENT, recent() + clock().toString()) }

    /** Those inside the window. One from the future is from before the clock was set back. */
    private fun recent(): Set<String> {
        val now = clock()
        return preferences
            .getStringSet(SPENT, emptySet())
            .orEmpty()
            .filter { it.toLong() in (now - BUDGET_MILLIS)..now }
            .toSet()
    }
}
