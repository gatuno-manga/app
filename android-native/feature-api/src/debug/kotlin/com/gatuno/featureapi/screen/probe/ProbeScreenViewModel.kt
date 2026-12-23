package com.gatuno.featureapi.screen.probe

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ProbeScreen
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.featureapi.route.Route
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.Serializable

/** The route of the probe screen: its one input, flat as every route field is. */
@Serializable
data class ProbeRoute(
    val start: Int,
) : Route

/**
 * The sample of a screen's ViewModel (#587), over the probe screen object that only the debug
 * bindings have. A feature's ViewModel has the same four parts: the handle, with the factory
 * that gets the object from `Core`; the state; one function per command; and, where the inputs
 * change while the screen is open, the call that saves them.
 */
class ProbeScreenViewModel(
    core: Core,
    inputs: ScreenInputs<ProbeRoute>,
) : ScreenViewModel<ProbeRoute>(core, inputs) {
    private val screen =
        handle(
            create = { inputs -> core.probeScreen(inputs.start) },
            current = ProbeScreen::state,
            updates = ProbeScreen::states,
        )

    val state: StateFlow<ProbeScreenState> = screen.state

    fun add(amount: Int) = screen.command { it.add(amount) }

    /** Saves where the screen is, as the reader saves its chapter and page. */
    fun startAt(start: Int) = replaceInputs(ProbeRoute(start))
}
