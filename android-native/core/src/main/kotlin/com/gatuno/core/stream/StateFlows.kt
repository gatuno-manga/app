package com.gatuno.core.stream

import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.AuthStateListener
import com.gatuno.core.ffi.Http
import com.gatuno.core.ffi.Reachability
import com.gatuno.core.ffi.ReachabilityListener
import com.gatuno.core.ffi.Session
import kotlinx.coroutines.flow.Flow

/**
 * The auth state: signed out, or signed in with the user id and the roles. It holds no token.
 * See [watchFlow] for what the flow guarantees.
 */
fun Session.authState(): Flow<AuthState> = watchFlow { sink -> subscribeAuthState(AuthStateRelay(sink)) }

/** Whether the server answers. See [watchFlow] for what the flow guarantees. */
fun Http.reachability(): Flow<Reachability> = watchFlow { sink -> subscribeReachability(ReachabilityRelay(sink)) }

private class AuthStateRelay(
    private val sink: WatchSink<AuthState>,
) : AuthStateListener {
    override fun value(state: AuthState) = sink.value(state)

    override fun closed() = sink.closed()
}

private class ReachabilityRelay(
    private val sink: WatchSink<Reachability>,
) : ReachabilityListener {
    override fun value(reachability: Reachability) = sink.value(reachability)

    override fun closed() = sink.closed()
}
