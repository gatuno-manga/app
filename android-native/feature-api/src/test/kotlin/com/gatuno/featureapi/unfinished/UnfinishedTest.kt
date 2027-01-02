package com.gatuno.featureapi.unfinished

import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.featureapi.screen.ScreenViewModel
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

private class Sender : ScreenViewModel<WelcomeRoute>(FakeCore(), screenInputsOf(WelcomeRoute)) {
    fun send(answer: CompletableDeferred<Unit>) = command { answer.await() }

    fun wait(answer: CompletableDeferred<Unit>) = unheld { answer.await() }
}

/** The work and the saves a restart of the app waits for (#924). */
@RunWith(RobolectricTestRunner::class)
class UnfinishedTest {
    @Before
    fun forget() = Unfinished.forget()

    @Test
    fun `a command of a screen is work until it ends, also when the core refuses it`() {
        val answer = CompletableDeferred<Unit>()

        Sender().send(answer)
        ShadowLooper.idleMainLooper()
        assertFalse(Unfinished.idle)

        answer.completeExceptionally(ErrorCode.Transient())
        ShadowLooper.idleMainLooper()
        assertTrue(Unfinished.idle)
    }

    @Test
    fun `a command that says it holds nothing back is no work`() {
        val answer = CompletableDeferred<Unit>()

        Sender().wait(answer)
        ShadowLooper.idleMainLooper()

        assertTrue(Unfinished.idle)
        answer.complete(Unit)
        ShadowLooper.idleMainLooper()
    }

    @Test
    fun `settling waits for the work, then runs the saves that are registered`() {
        val scope = CoroutineScope(Dispatchers.Unconfined)
        val done = mutableListOf<String>()
        val work = CompletableDeferred<Unit>()
        val registration = Unfinished.onSettle { done += "saved" }
        scope.launch { Unfinished.hold { work.await() } }

        scope.launch {
            Unfinished.settle()
            done += "settled"
        }
        assertEquals(emptyList<String>(), done)

        work.complete(Unit)
        assertEquals(listOf("saved", "settled"), done)

        registration.close()
        scope.launch { Unfinished.settle() }
        assertEquals(listOf("saved", "settled"), done)
    }

    @Test
    fun `the save registered last runs first, so a screen tells before its object stores`() {
        val done = mutableListOf<String>()
        Unfinished.onSettle { done += "store" }
        Unfinished.onSettle { done += "tell" }

        CoroutineScope(Dispatchers.Unconfined).launch { Unfinished.settle() }

        assertEquals(listOf("tell", "store"), done)
    }
}
