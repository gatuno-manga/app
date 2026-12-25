package com.gatuno.app.background

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** The "Cancel" action of the downloads notification (`DOWN-C10`): pauses every active chapter. */
internal class DownloadsCancelReceiver(
    private val startOf: (Context) -> CoreStart = ::ProcessCoreStart,
) : BroadcastReceiver() {
    // The system builds a receiver with no argument: Kotlin generates it from the default.
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val pending = goAsync()
        val start = startOf(context.applicationContext)
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val pausing =
            scope.launch {
                (start.awaitCore() as? CoreInit.Ready)?.let {
                    pauseAll(it.core)
                    // The run removes its notification as it ends, but on a cold process no run is
                    // left: the process died under it and only the notification stayed (#762).
                    DownloadsNotices(context.applicationContext).clearOngoing()
                }
            }
        // A receiver has about ten seconds, and Core may still be starting on a cold process. The
        // broadcast ends at the budget; the pause goes on in the scope after it, as far as the
        // system keeps the process alive. Nothing downloads without Core, so a process that
        // dies before Core starts has no run left to pause.
        scope.launch {
            withTimeoutOrNull(BROADCAST_BUDGET_MILLIS) { pausing.join() }
            pending.finish()
        }
    }

    /** Rust pauses the chapters; the run that was feeding the notification ends when the queue has no work. */
    internal suspend fun pauseAll(core: Core) = core.downloads().pauseAll()

    private companion object {
        /** Under the ten seconds a broadcast receiver has. */
        const val BROADCAST_BUDGET_MILLIS = 8_000L
    }
}
