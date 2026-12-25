package com.gatuno.app.background

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.start.CoreInit

/**
 * The base of every Worker of the shell (#564). It gets `Core` through the accessor, with no
 * Activity, and follows the init contract: a failed init is "retry with backoff", so the work
 * runs again later, in a process where the init may pass. A Worker holds no logic of its own:
 * it asks Rust what to do in [doWork].
 *
 * A failure that is not an init error (the library cannot be loaded, a Rust panic) is thrown by
 * the accessor and so by `doWork`: WorkManager records the work as failed, for good, and does
 * not retry it. The same failure in an Activity ends the process.
 */
internal abstract class CoreWorker(
    context: Context,
    parameters: WorkerParameters,
    private val start: CoreStart = ProcessCoreStart(context),
) : CoroutineWorker(context, parameters) {
    final override suspend fun doWork(): Result =
        when (val answer = start.awaitCore()) {
            is CoreInit.Ready -> doWork(answer.core)
            is CoreInit.Failed -> onInitFailed()
        }

    /** What a failed init ends the work with: it runs again later, with backoff. */
    protected open suspend fun onInitFailed(): Result = Result.retry()

    /** The work, over the `Core` of the process. */
    protected abstract suspend fun doWork(core: Core): Result
}
