package com.gatuno.features.welcome

import com.gatuno.core.ffi.FirstSetupException
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

private class CountingApp(
    private val gate: CompletableDeferred<Unit> = CompletableDeferred(),
    private val failure: FirstSetupException? = null,
) : FakeApp() {
    var calls = 0

    override suspend fun firstSetUp(url: String) {
        calls++
        gate.await()
        failure?.let { throw it }
    }
}

@RunWith(RobolectricTestRunner::class)
class WelcomeViewModelTest {
    private fun viewModel(app: FakeApp) =
        WelcomeViewModel(FakeCore().apply { this.app = app }, screenInputsOf(WelcomeRoute))

    @Test
    fun `two Connects while one is pending send one command`() {
        val gate = CompletableDeferred<Unit>()
        val app = CountingApp(gate)
        val model = viewModel(app)

        model.connect()
        model.connect()
        ShadowLooper.idleMainLooper()

        assertEquals(1, app.calls)
        assertTrue(model.state.value.connecting)
        gate.complete(Unit)
        ShadowLooper.idleMainLooper()
        // A success keeps the form busy: the shell leaves the screen.
        assertTrue(model.state.value.connecting)
        assertEquals(1, app.calls)
    }

    @Test
    fun `a failure ends the busy state and typing clears it`() {
        val gate = CompletableDeferred(Unit)
        val model = viewModel(CountingApp(gate, FirstSetupException.Tls()))

        model.urlChanged("https://x")
        model.connect()
        ShadowLooper.idleMainLooper()

        assertFalse(model.state.value.connecting)
        assertEquals(WelcomeFailure.Tls, model.state.value.failure)
        model.urlChanged("https://y")
        assertNull(model.state.value.failure)
        assertEquals("https://y", model.state.value.url)
    }
}
