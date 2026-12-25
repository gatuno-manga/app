package com.gatuno.app.probe

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.gatuno.app.background.DownloadsForegroundService
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.BookId
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * Drives the downloads of the debug build from outside its process (#762), for `:device-tests`.
 * Those tests cannot run inside the app: an instrumented process may start a foreground service
 * from the background, which the system refuses to the app itself, and it dies with the app.
 *
 * The extras are carried out in the order of [carryOut]. The result code is `RESULT_OK` once all
 * are done, or `RESULT_CANCELED` with the failure as the data, which `am broadcast` prints.
 */
internal class DownloadsProbe : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val pending = goAsync()
        CoroutineScope(Dispatchers.Default).launch {
            val failure = runCatching { carryOut(context, intent) }.exceptionOrNull()
            pending.setResult(if (failure == null) Activity.RESULT_OK else Activity.RESULT_CANCELED, "$failure", null)
            pending.finish()
        }
    }

    private suspend fun carryOut(
        context: Context,
        intent: Intent,
    ) {
        val core = (ProcessCoreStart(context.applicationContext).awaitCore() as CoreInit.Ready).core
        intent.getStringExtra("server")?.let { core.app().firstSetUp(it) }
        if (intent.hasExtra("signOut")) core.app().signOut()
        intent.getStringExtra("signIn")?.let { core.probeSignIn(it) }
        intent.getStringExtra("download")?.let { core.probeDownloadBook(BookId(it)) }
        if (intent.hasExtra("startService")) DownloadsForegroundService.start(context.applicationContext)
    }
}
