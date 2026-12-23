package com.gatuno.featureapi.screen.probe

import com.gatuno.core.ffi.ProbeScreen
import com.gatuno.core.ffi.ProbeScreenState
import com.gatuno.core.ffi.ProbeScreenStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import kotlinx.coroutines.flow.Flow

/**
 * The state stream of the probe screen. A feature writes one such function per screen object,
 * in its own module; see `watchFlow` for what the flow guarantees.
 */
fun ProbeScreen.states(): Flow<ProbeScreenState> = watchFlow { sink -> subscribeState(StateRelay(sink)) }

private class StateRelay(
    private val sink: WatchSink<ProbeScreenState>,
) : ProbeScreenStateListener {
    override fun value(state: ProbeScreenState) = sink.value(state)

    override fun closed() = sink.closed()
}
