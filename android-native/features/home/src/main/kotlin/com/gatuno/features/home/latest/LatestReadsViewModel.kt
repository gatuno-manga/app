package com.gatuno.features.home.latest

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.LatestReadsScreen
import com.gatuno.core.ffi.LatestReadsState
import com.gatuno.core.ffi.LatestReadsStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.LatestReadsRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/** The ViewModel of the reading history. The Rust object owns the entries, their pages and reloads. */
class LatestReadsViewModel(
    core: Core,
    inputs: ScreenInputs<LatestReadsRoute>,
) : ScreenViewModel<LatestReadsRoute>(core, inputs) {
    private val history =
        handle(create = { core.home().openLatestReads() }, current = { it.state() }, updates = { it.states() })

    val state: StateFlow<LatestReadsState> = history.state

    fun older() = history.command { it.older() }

    fun retry() = history.command { it.retry() }

    /** The page came on the display, which reads the history again. */
    fun shown() = history.command { it.shown() }

    /** The page left the display: a save made over it reads nothing. */
    fun hidden() = history.command { it.hidden() }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun LatestReadsScreen.states(): Flow<LatestReadsState> =
    watchFlow { sink -> subscribeState(LatestReadsStateRelay(sink)) }

private class LatestReadsStateRelay(
    private val sink: WatchSink<LatestReadsState>,
) : LatestReadsStateListener {
    override fun value(state: LatestReadsState) = sink.value(state)

    override fun closed() = sink.closed()
}
