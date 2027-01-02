package com.gatuno.featureapi.unfinished

import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.yield
import java.util.concurrent.CopyOnWriteArrayList

/**
 * What must be done before the app may end its own process (#924): the commands that run now, and
 * what is held only in memory until it is saved. The system can end a process at any time, and the
 * app must stand that; this is for the one time the app chooses the moment.
 */
object Unfinished {
    private val running = MutableStateFlow(0)
    private val saves = CopyOnWriteArrayList<suspend () -> Unit>()

    /** True while nothing runs under [hold]. */
    val idle: Boolean get() = running.value == 0

    /** For a test: work that a torn-down main looper never ended would count for the next. */
    @VisibleForTesting
    fun forget() {
        running.value = 0
        saves.clear()
    }

    /** Runs [block] as work that is not to be cut off. */
    suspend fun <T> hold(block: suspend () -> T): T {
        running.update { it + 1 }
        try {
            return block()
        } finally {
            running.update { it - 1 }
        }
    }

    /**
     * Has [save] run by every [settle] until the answer is closed. The last registered runs first:
     * what a screen holds is told before the object under it is asked to store.
     */
    fun onSettle(save: suspend () -> Unit): AutoCloseable {
        saves += save
        return AutoCloseable { saves -= save }
    }

    /** Returns once nothing runs and every registered save has run. */
    suspend fun settle() {
        do {
            running.first { it == 0 }
            saves.asReversed().forEach { save ->
                save()
                // A command the save sent from inside a coroutine starts only once this one yields.
                yield()
                running.first { it == 0 }
            }
        } while (!idle)
    }
}
