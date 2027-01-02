package com.gatuno.app.shell

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onAllNodesWithText
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ids.ChapterId
import com.gatuno.featureapi.route.ReaderRoute
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A chapter opened from a reader (`READ-C12`, `READ-G3`): it goes on the stack, over the one read. */
@RunWith(RobolectricTestRunner::class)
internal class ShellReaderTest : ShellTest() {
    private fun chapter(number: Int) =
        Destination.Reader(ChapterId("123e4567-e89b-12d3-a456-4266141740%02d".format(number)), null)

    private fun show() {
        compose.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
    }

    /** The chapter ids of the readers on the root stack, from the bottom. */
    private fun chapters(): List<String> {
        var found = emptyList<String>()
        compose.runOnUiThread {
            found =
                fixture.shell.stacks
                    .let { it.of(it.root) }
                    .mapNotNull { (routeOf(it) as? ReaderRoute)?.chapterId?.takeLast(2) }
        }
        return found
    }

    private fun read(vararg numbers: Int) {
        open("Home", chapter(numbers.first()))
        numbers.drop(1).forEach { open("Reader", chapter(it)) }
    }

    @Test
    fun a_chapter_opened_from_a_reader_goes_over_it_and_back_returns_one_at_a_time() {
        show()

        read(1, 2, 3)

        assertEquals(listOf("01", "02", "03"), chapters())
        back()
        assertEquals(listOf("01", "02"), chapters())
        back()
        assertEquals(listOf("01"), chapters())
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun the_same_chapter_asked_twice_is_opened_once() {
        show()

        read(1, 2, 2)

        assertEquals(listOf("01", "02"), chapters())
    }

    /** Only the chapter on top is not opened again: one further down is pushed like any other. */
    @Test
    fun a_chapter_that_is_further_down_the_stack_is_opened_again() {
        show()

        read(1, 2, 1)

        assertEquals(listOf("01", "02", "01"), chapters())
    }

    @Test
    fun ten_chapters_in_a_row_keep_only_the_one_on_screen_composed() {
        show()

        read(1, 2, 3, 4, 5, 6, 7, 8, 9, 10)

        assertEquals(10, chapters().size)
        compose.onAllNodesWithText("screen Reader").assertCountEquals(1)
    }

    @Test
    fun a_recreated_process_shows_the_chapter_that_was_on_screen_with_the_others_under_back() {
        val tester = StateRestorationTester(compose)
        tester.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
        read(1, 2)

        tester.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        assertEquals(listOf("01", "02"), chapters())
        screen("Reader").assertIsDisplayed()
    }
}
