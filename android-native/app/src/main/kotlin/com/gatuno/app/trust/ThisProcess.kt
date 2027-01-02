package com.gatuno.app.trust

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Process
import android.os.SystemClock
import android.util.Log
import com.gatuno.app.background.resumeDownloadsAfterRestart
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.start.CoreInit
import com.gatuno.core.stream.navigationState
import com.gatuno.featureapi.unfinished.Unfinished
import kotlinx.coroutines.flow.firstOrNull

/** The process of the app, on the device. */
internal class ThisProcess(
    private val context: Context,
    private val start: CoreStart = ProcessCoreStart(context),
    private val budget: RestartBudget = RestartBudget(context),
) : TrustingProcess {
    override fun cas(): Set<String> = deviceCas()

    override fun now(): Long = SystemClock.elapsedRealtime()

    override val idle: Boolean get() = Unfinished.idle

    override suspend fun settle() = Unfinished.settle()

    override suspend fun mayEnd(): Boolean = budget.left() && !changingServer()

    /** A core that could not be built runs no server change; one that does not say may be in one. */
    private suspend fun changingServer(): Boolean {
        val core = (start.awaitCore() as? CoreInit.Ready)?.core ?: return false
        return try {
            core
                .app()
                .navigationState()
                .firstOrNull()
                ?.serverChange != ServerChange.IDLE
        } catch (_: ErrorCode) {
            true
        }
    }

    override fun cover(front: Activity) {
        TrustRestartActivity.asked = true
        front.startActivity(Intent(front, TrustRestartActivity::class.java))
    }

    override suspend fun beforeEnd() = resumeDownloadsAfterRestart(context)

    override fun end() {
        budget.spend()
        Log.i("TrustStore", "the CAs of the device changed: the process ends")
        Process.killProcess(Process.myPid())
    }
}
