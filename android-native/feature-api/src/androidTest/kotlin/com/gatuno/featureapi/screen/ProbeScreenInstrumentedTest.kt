package com.gatuno.featureapi.screen

import android.app.Application
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.awaitCore
import com.gatuno.featureapi.screen.probe.ProbeRoute
import com.gatuno.featureapi.screen.probe.ProbeScreenViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.time.Duration.Companion.seconds

/**
 * The screen-object pattern through the real library (#587): the sample ViewModel creates the
 * probe object of `Core`, shows its state, sends it a command and, when its store is cleared,
 * closes it, which cancels the Rust subscription and drops the Rust object.
 *
 * It is the one test of the module that calls the accessor: the accessor builds `Core` once per
 * process, and every instrumented test of a module runs in one process.
 */
@RunWith(AndroidJUnit4::class)
class ProbeScreenInstrumentedTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext

    /**
     * The `Core` of the process, through the accessor a screen's host uses. The test APK of a
     * library has no application class of the app, so the test does what that class does
     * first: it registers the device values the accessor starts once `Core` is built.
     */
    private suspend fun core(): Core {
        instrumentation.runOnMainSync { DeviceValues.register(context.applicationContext as Application) }
        return when (val init = awaitCore(context)) {
            is CoreInit.Ready -> init.core
            is CoreInit.Failed -> throw AssertionError("Core was not built", init.error)
        }
    }

    /** The sample ViewModel in [store], built on the main thread as a screen's is. */
    private suspend fun viewModel(
        core: Core,
        store: ViewModelStore,
    ): ProbeScreenViewModel =
        withContext(Dispatchers.Main) {
            val factory =
                viewModelFactory { initializer { ProbeScreenViewModel(core, screenInputsOf(ProbeRoute(START))) } }
            ViewModelProvider.create(store, factory)[ProbeScreenViewModel::class]
        }

    @Test
    fun theProbeObjectIsCreatedShowsItsStateTakesACommandAndIsDroppedWhenItsViewModelIsCleared() {
        runBlocking {
            withTimeout(LIMIT) {
                val core = core()
                val store = ViewModelStore()

                val viewModel = viewModel(core, store)
                // The state is there when the ViewModel is, before the stream tells anything.
                assertEquals(ProbeScreenState(start = START, total = START), viewModel.state.value)
                assertEquals(1u, core.probeScreenCount())

                withContext(Dispatchers.Main) { viewModel.add(AMOUNT) }
                // The change comes through the stream: Rust tells it from a thread of its runtime.
                val changed = viewModel.state.first { it.total != START }
                assertEquals(ProbeScreenState(start = START, total = START + AMOUNT), changed)

                withContext(Dispatchers.Main) { store.clear() }
                // Rust drops the cancelled subscription on its own runtime, so the test waits for it.
                core.probeScreensClosed()
                assertEquals(0u, core.probeScreenCount())
                // The ViewModel is read after the wait, so it and its handle were reachable until
                // here: the close dropped the Rust object, not the collection of an object that
                // nobody closed. The state stays the last one.
                assertEquals(changed, viewModel.state.value)
            }
        }
    }

    private companion object {
        const val START = 3
        const val AMOUNT = 4

        /** Only reached when the pattern is broken. */
        val LIMIT = 60.seconds
    }
}
