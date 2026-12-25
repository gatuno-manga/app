package com.gatuno.features.settings

import com.gatuno.core.ffi.DiagnosticsScreen
import com.gatuno.core.ffi.LogFileList
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeDiagnosticsScreen
import com.gatuno.testing.fakes.FakeSettings
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper.idleMainLooper

@RunWith(RobolectricTestRunner::class)
class AboutViewModelTest {
    /** The command answers when the test says so. */
    private class SlowDiagnostics : FakeDiagnosticsScreen() {
        val files = CompletableDeferred<LogFileList>()
        var calls = 0

        override suspend fun logFiles(): LogFileList {
            calls++
            return files.await()
        }
    }

    private val diagnostics = SlowDiagnostics()
    private val settings =
        object : FakeSettings() {
            override fun openDiagnostics(): DiagnosticsScreen = diagnostics
        }
    private val viewModel = AboutViewModel(FakeCore().also { it.settings = settings }, screenInputsOf(AboutRoute))

    @Test
    fun `a tap while the files are listed or handed over is ignored`() {
        viewModel.ask(LogAction.Share)
        viewModel.ask(LogAction.Open)
        idleMainLooper()
        assertEquals(LogRequest.Listing, viewModel.request.value)

        diagnostics.files.complete(LogFileList(listOf(current.path)))
        idleMainLooper()
        viewModel.ask(LogAction.Open)
        idleMainLooper()

        assertEquals(LogRequest.Ready(LogAction.Share, listOf(current)), viewModel.request.value)
        assertEquals(1, diagnostics.calls)
    }

    @Test
    fun `the diagnostics object is closed with the page`() = assertClosesItsHandles(viewModel, diagnostics.script)
}
