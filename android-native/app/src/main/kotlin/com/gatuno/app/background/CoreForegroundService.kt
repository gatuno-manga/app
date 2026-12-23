package com.gatuno.app.background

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

    final override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val notice = foregroundNotice()
        ServiceCompat.startForeground(this, notice.id, notice.notification, notice.type)
        val start = startOf(applicationContext)
        scope.launch {
            when (val answer = start.awaitCore()) {
                is CoreInit.Ready -> onCommand(answer.core, startId)
                is CoreInit.Failed -> onInitFailed(answer.error, startId)
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
