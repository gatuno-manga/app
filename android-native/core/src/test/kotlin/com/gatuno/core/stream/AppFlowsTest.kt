package com.gatuno.core.stream

import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.NavigationListener
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.ffi.Standing
import com.gatuno.core.ffi.StartDestination
import com.gatuno.core.ffi.Subscription
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

private class WatchedApp : FakeApp() {
    lateinit var listener: NavigationListener
    val subscription = FakeSubscription()

    override fun subscribeNavigation(listener: NavigationListener): Subscription {
        this.listener = listener
        return subscription
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class AppFlowsTest {
    private val home =
        NavigationState(StartDestination.HOME, Cover.CLEAR, CoverBasis.LockOff, Standing.SignedIn, ServerChange.IDLE)
    private val locked = home.copy(cover = Cover.LOCKED)

    @Test
    fun theNavigationStateOfTheAppIsAFlowOfWhatTheListenerIsTold() =
        runTest {
            val app = WatchedApp()
            val core = FakeCore().apply { this.app = app }
            val seen = mutableListOf<NavigationState>()
            val collector = launch { core.app().navigationState().toList(seen) }
            runCurrent()

            app.listener.value(home)
            runCurrent()
            app.listener.value(locked)
            runCurrent()
            app.listener.value(locked.copy(standing = Standing.SignedOut(Destination.SettingsHub)))
            runCurrent()
            app.listener.closed()
            runCurrent()

            assertEquals(
                listOf(home, locked, locked.copy(standing = Standing.SignedOut(Destination.SettingsHub))),
                seen,
            )
            assertEquals(true, collector.isCompleted)
            assertEquals(1, app.subscription.cancelCount)
        }
}
