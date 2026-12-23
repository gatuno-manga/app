package com.gatuno.core.start

import android.content.Context
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async

/** What the accessor answers: the one `Core` of the process, or why it could not be built. */
sealed interface CoreInit {
    /** `Core` is built. Every caller of the process gets this same object. */
    data class Ready(
        val core: Core,
    ) : CoreInit

    /** `Core::new()` failed with [error]. Nothing is left running; see [retryCoreInit]. */
    data class Failed(
        val error: InitException,
    ) : CoreInit
}

/**
 * The one way to `Core` (#564): it is built once per process, off the main thread, on the first
 * call, and every caller (an Activity, a Worker, a foreground service) gets the same answer.
 *
 * A failed init is the answer of every later call too. It is tried again only after
 * [retryCoreInit], or in a new process.
 *
 * Never block on it (`runBlocking`): the detekt rule `NoBlockingOnCoreAccessor` fails that. A
 * callback passed in the config record never calls it, because it can run while `Core` is still
 * being built.
 */
suspend fun awaitCore(context: Context): CoreInit = ProcessCore.accessor(context).await()

/**
 * The explicit Retry of the init-error screen: forgets a failed init, so the next [awaitCore]
 * builds again. It does nothing while `Core` is being built or once it is built.
 */
fun retryCoreInit(context: Context) = ProcessCore.accessor(context).retry()

/** Builds `Core`. It blocks, and throws [InitException] with the cause when the start fails. */
internal fun interface CoreFactory {
    fun build(): Core
}

/**
 * A factory that reads the start values, builds `Core` from them and hands that `Core`, with
 * the values it was built from, to [supply] before any caller gets it. So the shell starts
 * supplying its values to that `Core` exactly once, on the thread that built it and whoever
 * asked first (#652). A build that failed supplies nothing, and a retry reads the values again.
 *
 * A [supply] that throws is a mistake of the build (a permission missing from the manifest):
 * the accessor throws it to every caller, as any failure that is no init error.
 */
internal fun <T> supplied(
    read: () -> T,
    build: (T) -> Core,
    supply: (Core, T) -> Unit,
): CoreFactory =
    CoreFactory {
        val values = read()
        build(values).also { supply(it, values) }
    }

/**
 * Builds `Core` once through [factory], on [dispatcher], and hands the same answer to every
 * caller. The build belongs to the accessor and not to the caller that started it: a caller
 * that is cancelled stops waiting and the build goes on for the others.
 *
 * A failure that is not an [InitException] (the library cannot be loaded, a Rust panic) is not
 * an init error: it is thrown to every caller and is not retried.
 */
internal class CoreAccessor(
    private val factory: CoreFactory,
    dispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private val scope = CoroutineScope(SupervisorJob() + dispatcher)
    private var attempt: Attempt? = null

    suspend fun await(): CoreInit = current().answer.await()

    /** Forgets the attempt when it failed with a typed init error; any other state is kept. */
    @Synchronized
    fun retry() {
        if (attempt?.failed == true) attempt = null
    }

    @Synchronized
    private fun current(): Attempt = attempt ?: Attempt().also { attempt = it }

    private fun build(running: Attempt): CoreInit =
        try {
            CoreInit.Ready(factory.build())
        } catch (error: InitException) {
            running.failed = true
            CoreInit.Failed(error)
        }

    /** One call of the factory, started when it is made. */
    private inner class Attempt {
        @Volatile
        var failed = false

        val answer: Deferred<CoreInit> = scope.async { build(this@Attempt) }
    }
}

/** The accessor of this process, made on the first call from the application context. */
private object ProcessCore {
    private var accessor: CoreAccessor? = null

    @Synchronized
    fun accessor(context: Context): CoreAccessor {
        val application = context.applicationContext
        return accessor ?: CoreAccessor(factory(application)).also { accessor = it }
    }

    /** `Core::new()` over the config record; the `Device` object it holds then gets the shell's values. */
    private fun factory(application: Context): CoreFactory =
        supplied(
            read = { DeviceValues.startValues(application) },
            build = { values -> Core(startConfig(application, values)) },
            supply = { core, values -> DeviceValues.start(application, core.device(), values) },
        )
}
