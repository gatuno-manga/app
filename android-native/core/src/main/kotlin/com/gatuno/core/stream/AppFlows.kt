package com.gatuno.core.stream

import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.GlobalState
import com.gatuno.core.ffi.GlobalStateListener
import com.gatuno.core.ffi.NavigationListener
import com.gatuno.core.ffi.NavigationState
import kotlinx.coroutines.flow.Flow

/**
 * Where the app must be (#551): the start destination, the cover, the auth state with the landing
 * of a signed-out user and the changing-server redirect. See [watchFlow] for what the flow
 * guarantees.
 */
fun App.navigationState(): Flow<NavigationState> =
    watchFlow { sink ->
        subscribeNavigation(NavigationRelay(sink))
    }

private class NavigationRelay(
    private val sink: WatchSink<NavigationState>,
) : NavigationListener {
    override fun value(state: NavigationState) = sink.value(state)

    override fun closed() = sink.closed()
}

/**
 * What the shell reads besides the navigation state (#571): whether the server answers, the fatal
 * error code and the settings detail. See [watchFlow] for what the flow guarantees.
 */
fun App.globalState(): Flow<GlobalState> =
    watchFlow { sink ->
        subscribeGlobalState(GlobalStateRelay(sink))
    }

private class GlobalStateRelay(
    private val sink: WatchSink<GlobalState>,
) : GlobalStateListener {
    override fun value(state: GlobalState) = sink.value(state)

    override fun closed() = sink.closed()
}
