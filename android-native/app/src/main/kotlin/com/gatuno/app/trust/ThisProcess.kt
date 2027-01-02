package com.gatuno.app.trust

import android.content.Context
import android.os.Process
import android.util.Log
import com.gatuno.app.background.resumeDownloadsAfterRestart

/** The process of the app, on the device. */
internal class ThisProcess(
    private val context: Context,
) : TrustingProcess {
    override fun cas(): Set<String> = deviceCas()

    override suspend fun beforeEnd() = resumeDownloadsAfterRestart(context)

    override fun end() {
        Log.i("TrustStore", "the CAs of the device changed: the process ends")
        Process.killProcess(Process.myPid())
    }
}
