package com.gatuno.featureapi.screen

import androidx.lifecycle.ViewModel
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.FakeScreenObject.Command
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A ViewModel that does with its screen object what [cleared] says, and nothing else. */
private class HandWrittenViewModel(
    private val cleared: () -> Unit,
) : ViewModel() {
    override fun onCleared() = cleared()
}

/**
 * What `:testing` gives a fake screen object and its test (#587): the states it tells, the
 * commands it received, the scripted answers, whether it was closed, and the close check.
 */
@RunWith(RobolectricTestRunner::class)
class FakeScreenObjectTest {
    private val screen = FakeScreenObject("first")

    /** The failure of the close check of [viewModel] over the fake of this test. */
    private fun failureOf(viewModel: ViewModel): AssertionError =
        assertThrows(AssertionError::class.java) { assertClosesItsHandles(viewModel, screen) }

    @Test
    fun `a subscriber is told the current state and then each state a test sets`() {
        val told = mutableListOf<String>()
        screen.state = "second"

        screen.subscribe(told::add) {}
        screen.state = "third"

        assertEquals(listOf("second", "third"), told)
        assertEquals("third", screen.state)
    }

    @Test
    fun `a cancelled subscription is told nothing more and is no longer counted`() {
        val told = mutableListOf<String>()
        val subscription = screen.subscribe(told::add) {}
        assertEquals(1, screen.subscriptionCount)

        subscription.cancel()
        screen.state = "second"

        assertEquals(listOf("first"), told)
        assertEquals(0, screen.subscriptionCount)
    }

    @Test
    fun `ending the stream tells every subscriber closed`() {
        var closed = 0
        screen.subscribe({}) { closed++ }

        screen.end()

        assertEquals(1, closed)
    }

    @Test
    fun `the commands are read in order with their arguments`() {
        screen.command<Unit>("open", 3, "page")
        screen.command<Unit>("retry")

        assertEquals(listOf(Command("open", listOf(3, "page")), Command("retry", emptyList())), screen.commands)
    }

    @Test
    fun `a scripted command answers its result and another one throws its error`() {
        val failure = IllegalStateException("storage full")
        screen.answer("count") { 7 }
        screen.answer("download") { throw failure }

        val count: Int = screen.command("count")
        val thrown = assertThrows(IllegalStateException::class.java) { screen.command<Unit>("download", 1) }

        assertEquals(7, count)
        assertSame(failure, thrown)
        assertEquals(listOf("count", "download"), screen.commands.map { it.name })
    }

    @Test
    fun `whether the object was closed is read`() {
        assertFalse(screen.closed)

        screen.close()

        assertTrue(screen.closed)
        assertEquals(1, screen.closeCount)
    }

    @Test
    fun `the close check passes on a ViewModel that closes its object once`() {
        assertClosesItsHandles(HandWrittenViewModel { screen.close() }, screen)
    }

    @Test
    fun `the close check fails on an object that is still open`() {
        val failure = failureOf(HandWrittenViewModel {})

        assertTrue(failure.message.orEmpty().contains("still open"))
    }

    @Test
    fun `the close check fails on an object that was closed twice`() {
        val twice =
            HandWrittenViewModel {
                screen.close()
                screen.close()
            }

        val failure = failureOf(twice)

        assertTrue(failure.message.orEmpty().contains("closed 2 times"))
    }

    @Test
    fun `the close check fails on an object whose state is still subscribed to`() {
        screen.subscribe({}) {}

        val failure = failureOf(HandWrittenViewModel { screen.close() })

        assertTrue(failure.message.orEmpty().contains("subscription"))
    }

    @Test
    fun `the close check passes on a ViewModel with no screen object`() {
        var cleared = 0

        assertClosesItsHandles(HandWrittenViewModel { cleared++ })

        assertEquals(1, cleared)
    }
}
