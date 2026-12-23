package com.gatuno.app.background

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.app.ServiceCompat
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** What a foreground service shows from its first moment: the notification, its id and the service type. */
internal data class ForegroundNotice(
    val id: Int,
    val notification: Notification,
    val type: Int,
)

/**
 * The base of every foreground service of the shell (#564). It follows the init contract: each
 * start command calls `startForeground` first and only then waits for the accessor, because
 * the system gives a started foreground service a few seconds to show its notification and
 * building `Core` can take longer.
 *
 * The manifest entry of a subclass needs `android:foregroundServiceType` and the manifest the
 * matching `FOREGROUND_SERVICE_*` permission: from API 34, the minimum here, `startForeground`
 * throws without them. That is a mistake of the build and is left to crash.
 *
 * The system can refuse a start made from the background
 * (`ForegroundServiceStartNotAllowedException`). The command then ends and [onForegroundRefused]
 * is told; the accessor is not asked and nothing crashes.
 *
 * A failure of the accessor that is not an init error (the library cannot be loaded, a Rust
 * panic) is not caught: it ends the process, as it does in an Activity.
 *
 * A subclass has a constructor with no argument and passes nothing: [startOf] is there for a test.
 */
internal abstract class CoreForegroundService(
    private val startOf: (Context) -> CoreStart = ::ProcessCoreStart,
) : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    /** The notification of the service; it is shown before `Core` exists, so it needs none. */
    protected abstract fun foregroundNotice(): ForegroundNotice

    /** The command with id [startId], over the `Core` of the process. */
    protected abstract suspend fun onCommand(
        core: Core,
        startId: Int,
    )

    /** The init failed with [error]: by default the command with id [startId] ends. */
    protected open fun onInitFailed(
        error: InitException,
        startId: Int,
    ) {
        stopSelf(startId)
    }

    /**
     * The system refused to put the service in the foreground for the command with id
     * [startId], which has already ended. By default nothing more happens: the work is still
     * queued in Rust, and the caller that started the service decides when to try again.
     */
    protected open fun onForegroundRefused(startId: Int) = Unit

    final override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (enterForeground()) {
            awaitCore(startId)
        } else {
            stopSelf(startId)
            onForegroundRefused(startId)
        }
        return START_NOT_STICKY
    }

    /** Shows the notification; false when the system does not allow a foreground start now. */
    private fun enterForeground(): Boolean {
        val notice = foregroundNotice()
        return try {
            ServiceCompat.startForeground(this, notice.id, notice.notification, notice.type)
            true
        } catch (_: ForegroundServiceStartNotAllowedException) {
            false
        }
    }

    private fun awaitCore(startId: Int) {
        val start = startOf(applicationContext)
        scope.launch {
            when (val answer = start.awaitCore()) {
                is CoreInit.Ready -> onCommand(answer.core, startId)
                is CoreInit.Failed -> onInitFailed(answer.error, startId)
            }
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
