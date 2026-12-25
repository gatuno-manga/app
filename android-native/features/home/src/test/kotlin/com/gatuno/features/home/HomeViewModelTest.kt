package com.gatuno.features.home

import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.HomeStatus
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeAccount
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** The ViewModel of the home: it bridges the object of #441 and closes it (`HOME-G1`). */
@RunWith(RobolectricTestRunner::class)
class HomeViewModelTest {
    private val fixture = HomeFixture()

    private fun viewModel() =
        HomeViewModel(fixture.core, screenInputsOf(HomeRoute)).also { ShadowLooper.idleMainLooper() }

    @Test
    fun `it shows the state of the object, first and after each change`() {
        val model = viewModel()
        assertEquals(ready(), model.state.value)

        fixture.screen.script.state = nothing(HomeStatus.Empty)
        ShadowLooper.idleMainLooper()

        assertEquals(HomeStatus.Empty, model.state.value.status)
    }

    @Test
    fun `it closes the object and ends every subscription when the entry leaves the back stack`() {
        val model = viewModel()
        assertEquals(1, fixture.account.script.subscriptionCount)
        assertEquals(1, fixture.app.script.subscriptionCount)

        assertClosesItsHandles(model, fixture.screen.script)

        assertEquals(0, fixture.account.script.subscriptionCount)
        assertEquals(0, fixture.app.script.subscriptionCount)
        model.retry()
        ShadowLooper.idleMainLooper()
        assertEquals(0, fixture.screen.script.commands.size)
    }

    @Test
    fun `a core that refuses the profile leaves the home working`() {
        fixture.core.account =
            object : FakeAccount() {
                override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
                    throw ErrorCode.ChangingServer()
            }
        val model = viewModel()

        assertNull(model.profile.value)
        assertEquals(Connection.ONLINE, model.connection.value)
        assertEquals(ready(), model.state.value)
    }

    @Test
    fun `it holds the last profile`() {
        val model = viewModel()

        fixture.account.script.state = ProfileSummary.Guest
        ShadowLooper.idleMainLooper()

        assertEquals(ProfileSummary.Guest, model.profile.value)
    }
}
