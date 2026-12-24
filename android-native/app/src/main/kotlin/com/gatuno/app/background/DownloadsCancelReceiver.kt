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
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch {
            try {
                (start.awaitCore() as? CoreInit.Ready)?.let { pauseAll(it.core) }
            } finally {
                pending.finish()
            }
        }
    }

    /** Rust pauses the chapters; the run that was feeding the notification ends when the queue has no work. */
    internal suspend fun pauseAll(core: Core) = core.downloads().pauseAll()
}
