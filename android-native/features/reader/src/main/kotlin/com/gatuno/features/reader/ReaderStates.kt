package com.gatuno.features.reader

import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import kotlinx.coroutines.flow.Flow

/** The state stream of the reader screen object; see `watchFlow` for what the flow guarantees. */
internal fun ReaderScreen.states(): Flow<ReaderState> = watchFlow { sink -> subscribeState(StateRelay(sink)) }

private class StateRelay(
    private val sink: WatchSink<ReaderState>,
) : ReaderStateListener {
    override fun value(state: ReaderState) = sink.value(state)

    override fun closed() = sink.closed()
}
