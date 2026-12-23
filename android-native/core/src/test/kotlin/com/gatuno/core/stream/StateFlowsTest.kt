package com.gatuno.core.stream

import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.AuthStateListener
import com.gatuno.core.ffi.Reachability
import com.gatuno.core.ffi.ReachabilityListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ids.UserId
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeHttp
import com.gatuno.testing.fakes.FakeSession
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A session whose auth state the test tells, as Rust would. */
private class WatchedSession : FakeSession() {
    lateinit var listener: AuthStateListener
    val subscription = FakeSubscription()

    override fun subscribeAuthState(listener: AuthStateListener): Subscription {
        this.listener = listener
        return subscription
    }
}

/** A client whose reachability the test tells, as Rust would. */
private class WatchedHttp : FakeHttp() {
    lateinit var listener: ReachabilityListener
    val subscription = FakeSubscription()

    override fun subscribeReachability(listener: ReachabilityListener): Subscription {
        this.listener = listener
        return subscription
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class StateFlowsTest {
    private val signedIn = AuthState.SignedIn(UserId("123e4567-e89b-12d3-a456-426614174000"), listOf("admin"))

    @Test
    fun theAuthStateOfCoreIsAFlowOfWhatTheListenerIsTold() =
        runTest {
            val session = WatchedSession()
            val core = FakeCore().apply { this.session = session }
            val seen = mutableListOf<AuthState>()
            val collector = launch { core.session().authState().toList(seen) }
            runCurrent()

            session.listener.value(AuthState.SignedOut)
            runCurrent()
            session.listener.value(signedIn)
            runCurrent()
            session.listener.closed()
            runCurrent()

            assertEquals(listOf(AuthState.SignedOut, signedIn), seen)
            assertTrue(collector.isCompleted)
            assertEquals(1, session.subscription.cancelCount)
        }

    @Test
    fun theReachabilityOfCoreIsAFlowOfWhatTheListenerIsTold() =
        runTest {
            val http = WatchedHttp()
            val core = FakeCore().apply { this.http = http }
            val seen = mutableListOf<Reachability>()
            val collector = launch { core.http().reachability().toList(seen) }
            runCurrent()

            http.listener.value(Reachability.REACHABLE)
            runCurrent()
            http.listener.value(Reachability.UNREACHABLE)
            runCurrent()
            collector.cancel()
            runCurrent()

            assertEquals(listOf(Reachability.REACHABLE, Reachability.UNREACHABLE), seen)
            assertEquals(1, http.subscription.cancelCount)
        }
}
