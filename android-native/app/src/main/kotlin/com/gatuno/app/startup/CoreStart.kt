package com.gatuno.app.startup

import android.content.Context
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.retryCoreInit
import com.gatuno.core.start.awaitCore as awaitProcessCore

/**
 * The `Core` accessor as the shell's components take it, so a test hands them a fake. The one
 * implementation is [ProcessCoreStart]; nothing else reaches `Core`.
 */
internal interface CoreStart {
    /** The `Core` of the process or the typed init error; see `awaitCore` in `:core`. */
    suspend fun awaitCore(): CoreInit

    /** The explicit Retry: the next [awaitCore] builds again when the last init failed. */
    fun retry()
}

/** The accessor of this process. */
internal class ProcessCoreStart(
    private val context: Context,
) : CoreStart {
    override suspend fun awaitCore(): CoreInit = awaitProcessCore(context)

    override fun retry() = retryCoreInit(context)
}
