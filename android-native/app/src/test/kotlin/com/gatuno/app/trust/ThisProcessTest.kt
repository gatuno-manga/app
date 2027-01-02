package com.gatuno.app.trust

import android.content.Context
import androidx.core.content.edit
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.NavigationListener
import com.gatuno.core.ffi.NavigationState
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.ffi.Standing
import com.gatuno.core.ffi.StartDestination
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private class AppThatTells(
    private val change: ServerChange?,
) : FakeApp() {
    override fun subscribeNavigation(listener: NavigationListener): Subscription {
        val serverChange = change ?: throw ErrorCode.ChangingServer()
        listener.value(
            NavigationState(StartDestination.HOME, Cover.CLEAR, CoverBasis.LockOff, Standing.SignedIn, serverChange),
        )
        return FakeSubscription()
    }
}

@RunWith(RobolectricTestRunner::class)
class ThisProcessTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private var time = 100 * BUDGET_MILLIS

    private fun budget() = RestartBudget(context) { time }

    private fun process(change: ServerChange?): ThisProcess {
        val start = FakeCoreStart()
        start.answer(CoreInit.Ready(FakeCore().apply { app = AppThatTells(change) }))
        return ThisProcess(context, start, budget())
    }

    @Before
    fun clear() {
        context.getSharedPreferences("trust-restarts", Context.MODE_PRIVATE).edit(commit = true) { clear() }
    }

    @Test
    fun `the process may end when no server change runs`() =
        runTest {
            assertTrue(process(ServerChange.IDLE).mayEnd())
        }

    @Test
    fun `it may not end in the middle of a server change`() =
        runTest {
            assertFalse(process(ServerChange.CHANGING).mayEnd())
        }

    @Test
    fun `it may not end while the core does not say`() =
        runTest {
            assertFalse(process(null).mayEnd())
        }

    /** A new [RestartBudget] each time, as each new process makes one. */
    @Test
    fun `it ends itself no more than the limit within the window`() =
        runTest {
            repeat(BUDGET_RESTARTS) {
                assertTrue(process(ServerChange.IDLE).mayEnd())
                budget().spend()
                time += 1
            }
            assertFalse(process(ServerChange.IDLE).mayEnd())

            time += BUDGET_MILLIS
            assertTrue(process(ServerChange.IDLE).mayEnd())
        }

    @Test
    fun `a clock that was set back does not use the limit up for good`() {
        repeat(BUDGET_RESTARTS) {
            budget().spend()
            time += 1
        }

        time -= BUDGET_MILLIS

        assertEquals(true, budget().left())
    }
}
