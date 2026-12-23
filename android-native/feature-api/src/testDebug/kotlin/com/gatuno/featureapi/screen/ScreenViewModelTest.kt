package com.gatuno.featureapi.screen

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ProbeScreen
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.core.ffi.ProbeScreenStateListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.probe.ProbeRoute
import com.gatuno.featureapi.screen.probe.ProbeScreenViewModel
import com.gatuno.featureapi.screen.probe.states
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeProbeCore
import com.gatuno.testing.fakes.FakeProbeScreen
import com.gatuno.testing.fakes.FakeScreenObject.Command
import kotlinx.coroutines.flow.StateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A screen with two independent parts: one handle each, as the book requests screen has. */
private class TwoPartViewModel(
    core: Core,
    inputs: ScreenInputs<ProbeRoute>,
) : ScreenViewModel<ProbeRoute>(core, inputs) {
    private val list = probe { inputs -> core.probeScreen(inputs.start) }
    private val form = probe { inputs -> core.probeScreen(-inputs.start) }

    val listState: StateFlow<ProbeScreenState> = list.state
    val formState: StateFlow<ProbeScreenState> = form.state

    fun addToForm(amount: Int) = form.command { it.add(amount) }

    private fun probe(create: (ProbeRoute) -> ProbeScreen) = handle(create, ProbeScreen::state, ProbeScreen::states)
}

/**
 * A screen whose object takes no argument, as the challenge object does: [open] is all its
 * factory calls, and nothing is read from the route.
 */
private class NoArgumentViewModel(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
    open: () -> ProbeScreen,
) : ScreenViewModel<HomeRoute>(core, inputs) {
    private val screen = handle({ open() }, ProbeScreen::state, ProbeScreen::states)

    val state: StateFlow<ProbeScreenState> = screen.state

    fun add(amount: Int) = screen.command { it.add(amount) }
}

/** A probe screen whose state stream the core refuses, as it does once its gate is closed. */
private class RefusingScreen : FakeProbeScreen(ProbeScreenState(start = 0, total = 0)) {
    override fun subscribeState(listener: ProbeScreenStateListener): Subscription = throw ErrorCode.ChangingServer()
}

/** The base class over the fake of the probe screen object: no Rust library is loaded. */
@RunWith(RobolectricTestRunner::class)
class ScreenViewModelTest {
    private val core = FakeProbeCore()

    private fun probeViewModel(start: Int = 3) = ProbeScreenViewModel(core, screenInputsOf(ProbeRoute(start)))

    @Test
    fun `the object is created from the inputs and its current state is the first state`() {
        val viewModel = probeViewModel(start = 3)

        assertEquals(ProbeScreenState(start = 3, total = 3), viewModel.state.value)
        assertEquals(1, core.screens.size)
    }

    @Test
    fun `the first state is the one the object has, not the one the stream tells later`() {
        // The real stream tells its first value from another thread, after the ViewModel is built.
        val silent =
            object : FakeProbeScreen(ProbeScreenState(start = 5, total = 8)) {
                override fun subscribeState(listener: ProbeScreenStateListener): Subscription =
                    script.subscribe({}, listener::closed)
            }

        val viewModel = NoArgumentViewModel(core, screenInputsOf(HomeRoute)) { silent }

        assertEquals(ProbeScreenState(start = 5, total = 8), viewModel.state.value)
    }

    @Test
    fun `a change of the object's state reaches the StateFlow`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()

        screen.script.state = ProbeScreenState(start = 3, total = 10)

        assertEquals(ProbeScreenState(start = 3, total = 10), viewModel.state.value)
    }

    @Test
    fun `a command reaches the object with its argument`() {
        val viewModel = probeViewModel()

        viewModel.add(4)

        assertEquals(
            listOf(Command("add", listOf(4))),
            core.screens
                .single()
                .script.commands,
        )
    }

    @Test
    fun `clearing the ViewModel closes the object once and cancels its state subscription`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()
        assertFalse(screen.script.closed)
        assertEquals(1, screen.script.subscriptionCount)

        assertClosesItsHandles(viewModel, screen.script)

        assertEquals(1, screen.script.closeCount)
        assertEquals(0, screen.script.subscriptionCount)
    }

    @Test
    fun `a command the core refuses is shown as state and does not throw`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()
        screen.script.answer("add") { throw ErrorCode.ChangingServer() }
        assertFalse(viewModel.commandRefused.value)

        viewModel.add(4)

        assertTrue(viewModel.commandRefused.value)
        assertEquals(listOf(Command("add", listOf(4))), screen.script.commands)
        // The screen still works after a refusal.
        screen.script.answer("add") { Unit }
        viewModel.add(1)
        assertEquals(2, screen.script.commands.size)
    }

    @Test
    fun `a command that fails with something else is not swallowed`() {
        val viewModel = probeViewModel()
        core.screens
            .single()
            .script
            .answer("add") { error("a bug") }

        // The error leaves the coroutine of the scope, which ends the process in production; the
        // test only checks that the base class did not catch it as a refusal.
        runCatching { viewModel.add(1) }

        assertFalse(viewModel.commandRefused.value)
    }

    @Test
    fun `the object is created and its first state read on the calling thread`() {
        val threads = mutableListOf<Thread>()
        val screen = FakeProbeScreen(ProbeScreenState(start = 1, total = 1))

        val caller = Thread.currentThread()
        object : ScreenViewModel<ProbeRoute>(core, screenInputsOf(ProbeRoute(1))) {
            init {
                handle(
                    create = {
                        threads += Thread.currentThread()
                        screen
                    },
                    current = {
                        threads += Thread.currentThread()
                        it.state()
                    },
                    updates = ProbeScreen::states,
                )
            }
        }

        assertEquals(listOf(caller, caller), threads)
    }

    @Test
    fun `a command after the ViewModel was cleared does nothing and does not throw`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()
        assertClosesItsHandles(viewModel, screen.script)

        viewModel.add(4)

        assertEquals(emptyList<Command>(), screen.script.commands)
    }

    @Test
    fun `a change after the ViewModel was cleared is not shown`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()
        assertClosesItsHandles(viewModel, screen.script)

        screen.script.state = ProbeScreenState(start = 3, total = 99)

        assertEquals(ProbeScreenState(start = 3, total = 3), viewModel.state.value)
    }

    @Test
    fun `two handles have their own objects and states and both are closed`() {
        val viewModel = TwoPartViewModel(core, screenInputsOf(ProbeRoute(2)))
        val (list, form) = core.screens

        viewModel.addToForm(1)
        form.script.state = ProbeScreenState(start = -2, total = -1)

        assertEquals(ProbeScreenState(start = 2, total = 2), viewModel.listState.value)
        assertEquals(ProbeScreenState(start = -2, total = -1), viewModel.formState.value)
        assertEquals(emptyList<Command>(), list.script.commands)
        assertEquals(listOf(Command("add", listOf(1))), form.script.commands)
        assertClosesItsHandles(viewModel, list.script, form.script)
    }

    @Test
    fun `an object that takes no argument is created bound and closed as any other`() {
        val screen = FakeProbeScreen(ProbeScreenState(start = 0, total = 0))
        val viewModel = NoArgumentViewModel(core, screenInputsOf(HomeRoute)) { screen }

        viewModel.add(2)
        screen.script.state = ProbeScreenState(start = 0, total = 2)

        assertEquals(ProbeScreenState(start = 0, total = 2), viewModel.state.value)
        assertEquals(listOf(Command("add", listOf(2))), screen.script.commands)
        assertClosesItsHandles(viewModel, screen.script)
    }

    @Test
    fun `replaced inputs are what a ViewModel built from the saved state receives`() {
        val saved = savedStateOf(ProbeRoute(1))
        val first = ProbeScreenViewModel(core, saved.screenInputs())

        first.startAt(9)

        // Replacing the inputs creates nothing: the open object goes on.
        assertEquals(1, core.screens.size)
        val rebuilt = ProbeScreenViewModel(core, saved.screenInputs())
        assertEquals(ProbeScreenState(start = 9, total = 9), rebuilt.state.value)
    }

    @Test
    fun `a factory that fails closes the objects created before it and follows no stream`() {
        val first = FakeProbeScreen(ProbeScreenState(start = 1, total = 1))
        val failure = IllegalStateException("no second part")

        val thrown =
            assertThrows(IllegalStateException::class.java) {
                FailingSecondPartViewModel(core, screenInputsOf(HomeRoute), first to failure)
            }

        assertSame(failure, thrown)
        assertEquals(1, first.script.closeCount)
        assertEquals(0, first.script.subscriptionCount)
    }

    @Test
    fun `a state stream the core refuses leaves the first state and the object is still closed`() {
        val screen = RefusingScreen()
        val viewModel = NoArgumentViewModel(core, screenInputsOf(HomeRoute)) { screen }

        assertEquals(ProbeScreenState(start = 0, total = 0), viewModel.state.value)
        assertClosesItsHandles(viewModel, screen.script)
    }

    @Test
    fun `a state stream that ends leaves the last state`() {
        val viewModel = probeViewModel()
        val screen = core.screens.single()
        screen.script.state = ProbeScreenState(start = 3, total = 4)

        screen.script.end()

        assertEquals(ProbeScreenState(start = 3, total = 4), viewModel.state.value)
        assertClosesItsHandles(viewModel, screen.script)
    }

    @Test
    fun `the close check fails on an object its ViewModel did not close`() {
        val viewModel = probeViewModel()
        val stranger = FakeProbeScreen(ProbeScreenState(start = 0, total = 0))

        val failure = assertThrows(AssertionError::class.java) { assertClosesItsHandles(viewModel, stranger.script) }

        assertTrue(failure.message.orEmpty().contains("still open"))
    }
}

/** A screen whose second part cannot be created. */
private class FailingSecondPartViewModel(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
    parts: Pair<ProbeScreen, Exception>,
) : ScreenViewModel<HomeRoute>(core, inputs) {
    init {
        handle({ parts.first }, ProbeScreen::state, ProbeScreen::states)
        handle<ProbeScreen, ProbeScreenState>({ throw parts.second }, ProbeScreen::state, ProbeScreen::states)
    }
}
