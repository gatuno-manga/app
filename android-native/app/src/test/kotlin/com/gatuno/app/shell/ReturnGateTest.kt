package com.gatuno.app.shell

import android.view.View
import android.view.inspector.WindowInspector
import androidx.activity.ComponentActivity
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.window.Dialog
import com.gatuno.core.device.ElapsedRealtime
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.stream.navigationState
import com.gatuno.featureapi.window.activity
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper
import java.util.concurrent.TimeUnit

/**
 * A return shows nothing of the app before the core said whether it locks (#431). The core is held: it
 * answers a return only when the test says so.
 */
@RunWith(RobolectricTestRunner::class)
@Config(instrumentedPackages = [OWN_SANDBOX])
internal class ReturnGateTest {
    private val fixture = ShellFixture()
    private var covers = ShellCovers(locked = { Text(COVER) })
    private var now = at(1, AppState.FOREGROUND)
    private var controller = started()
    private lateinit var gate: ReturnGate

    /** What was on the screen after each task of the main thread since the last [leave]; frames are among them. */
    private val frames = mutableListOf<List<String>>()

    private fun at(
        millis: Int,
        state: AppState,
    ) = Lifecycle(state, ElapsedRealtime(millis.toULong()))

    private fun started() = Robolectric.buildActivity(ComponentActivity::class.java).setup()

    private fun basis(of: Lifecycle = now) = CoverBasis.AsOf(of)

    /** Compose has one frame dispatcher for the process: a frame still asked for would stop those of the next test. */
    @After
    fun leaveNoFrame() {
        controller.close()
        ShadowLooper.idleMainLooper()
    }

    private fun settle() {
        val main = ShadowLooper.shadowMainLooper()
        while (!main.isIdle) {
            main.runOneTask()
            frames.add(shownTexts())
        }
        main.idle()
    }

    private fun show() {
        val made = ReturnGate(controller.get()) { now }.also { gate = it }
        fixture.gate = made
        made.setContent {
            LaunchedEffect(made) { made.follow(fixture.core.app().navigationState()) }
            fixture.Shell(ShellFixture.COMPACT, options = ShellOptions(covers))
        }
        settle()
    }

    private fun open(cover: Cover = Cover.CLEAR) {
        fixture.app.current = NAV.copy(cover = cover, coverBasis = basis())
        show()
    }

    private fun tell(
        cover: Cover,
        basis: CoverBasis = basis(),
    ) {
        fixture.app.tell(NAV.copy(cover = cover, coverBasis = basis))
        settle()
    }

    private fun leave(activity: ActivityController<ComponentActivity> = controller) {
        activity.pause().stop()
        now = at(LEFT, AppState.BACKGROUND)
        tell(fixture.app.current.cover)
        frames.clear()
    }

    /** The Activity is back on the screen; the core has not handled it. */
    private fun comeBack() {
        now = at(BACK, AppState.FOREGROUND)
        controller.restart().start().resume()
        settle()
    }

    private fun openDialog() {
        // A menu asks for a frame all the time, so the main looper would never be idle.
        fixture.screens.dialog = true
        settle()
        assertTrue(DIALOG in shownTexts())
    }

    private fun assertNothingOfTheApp() {
        assertEquals(emptyList<String>(), shownTexts())
        assertEquals("something was on the screen", emptySet<String>(), frames.flatten().toSet())
        val focusable = WindowInspector.getGlobalWindowViews().filter { it.findFocus() is RootForTest }
        assertEquals(emptyList<View>(), focusable)
    }

    @Test
    fun a_return_that_does_not_lock_shows_the_app_as_it_was_and_only_then() {
        open()
        openDialog()
        val composed = fixture.screens.entered.toList()
        leave()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.CLEAR)

        assertTrue(SCREEN in shownTexts())
        assertTrue("the dialog is back", DIALOG in shownTexts())
        assertEquals("nothing was composed anew", composed, fixture.screens.entered)
    }

    /** The sheet of a book card is drawn only while its page is started: leaving would take it away. */
    @Test
    fun a_sheet_of_a_book_card_is_as_it_was_after_a_return_that_does_not_lock() {
        open()
        fixture.screens.sheet = true
        settle()
        val window = WindowInspector.getGlobalWindowViews().last()
        assertTrue(SHEET in shownTexts())
        leave()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.CLEAR)
        assertTrue(SHEET in shownTexts())
        assertSame("the sheet was opened anew", window, WindowInspector.getGlobalWindowViews().last())
    }

    @Test
    fun a_sheet_of_a_book_card_waits_under_the_cover_for_the_unlock() {
        open()
        fixture.screens.sheet = true
        settle()
        leave()
        comeBack()
        tell(Cover.LOCKED)
        assertEquals(setOf(COVER), frames.flatten().toSet())

        tell(Cover.CLEAR)
        assertTrue(SHEET in shownTexts())
    }

    @Test
    fun a_return_that_locks_shows_the_cover_and_no_frame_of_the_app() {
        open()
        openDialog()
        leave()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.LOCKED)

        assertEquals(listOf(COVER), shownTexts())
        assertEquals("the app was on the screen", setOf(COVER), frames.flatten().toSet())
    }

    @Test
    fun a_core_that_answers_before_the_first_frame_costs_none() {
        open()
        leave()
        now = at(BACK, AppState.FOREGROUND)
        controller.restart().start()
        fixture.app.tell(NAV.copy(cover = Cover.LOCKED, coverBasis = basis()))
        controller.resume()
        settle()

        assertEquals(listOf(COVER), shownTexts())
        assertEquals(setOf(COVER), frames.flatten().toSet())
    }

    @Test
    fun a_core_that_does_not_answer_leaves_the_cover_on_the_screen_until_it_does() {
        open()
        openDialog()
        leave()
        comeBack()
        ShadowLooper.idleMainLooper(ANSWER_MS, TimeUnit.MILLISECONDS)
        settle()
        assertEquals(listOf(COVER), shownTexts())
        assertFalse(gate.clear)

        tell(Cover.CLEAR)

        assertTrue(SCREEN in shownTexts())
        assertFalse(COVER in shownTexts())
        assertTrue(gate.clear)
        assertFalse("the app showed first", frames.first { it.isNotEmpty() }.contains(SCREEN))
    }

    @Test
    fun a_second_leave_before_the_answer_keeps_the_app_hidden() {
        open()
        openDialog()
        leave()
        comeBack()
        controller.pause().stop()
        // The answer to the return before comes while the app is away.
        tell(Cover.CLEAR)
        frames.clear()
        now = at(BACK + 1, AppState.FOREGROUND)
        controller.restart().start().resume()
        settle()
        assertNothingOfTheApp()

        tell(Cover.CLEAR)
        assertTrue(DIALOG in shownTexts())
    }

    @Test
    fun an_activity_made_again_for_a_return_composes_no_screen_before_the_answer() {
        open()
        leave()
        controller.destroy()
        fixture.screens.composed.clear()
        now = at(BACK, AppState.FOREGROUND)
        controller = started()
        show()
        assertEquals(emptyList<String>(), shownTexts())
        assertEquals(emptyList<String>(), fixture.screens.composed)

        tell(Cover.LOCKED)
        assertEquals(listOf(COVER), shownTexts())
        assertEquals(emptyList<String>(), fixture.screens.composed)
    }

    @Test
    fun what_a_screen_opens_while_the_app_is_away_is_not_shown_before_the_answer() {
        open()
        leave()
        fixture.screens.dialog = true
        settle()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.LOCKED)
        assertEquals(listOf(COVER), shownTexts())
        tell(Cover.CLEAR)
        assertTrue(DIALOG in shownTexts())
    }

    private class Visit(
        cover: Cover,
    ) {
        val fixture = ShellFixture()
        val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()

        init {
            val first = Lifecycle(AppState.FOREGROUND, ElapsedRealtime(1uL))
            fixture.app.current = NAV.copy(cover = cover, coverBasis = CoverBasis.AsOf(first))
            // The app never leaves the foreground: one Activity or the other is always started.
            val gate = ReturnGate(controller.get()) { first }
            fixture.gate = gate
            gate.setContent {
                LaunchedEffect(gate) { gate.follow(fixture.core.app().navigationState()) }
                fixture.Shell(ShellFixture.COMPACT)
            }
            fixture.screens.dialog = true
        }

        val content: View = controller.get().findViewById(android.R.id.content)

        /** Its content and its dialog are on the screen. */
        val shown get() = content.visibility == View.VISIBLE && dialogs.all { it.visibility == View.VISIBLE }

        private val dialogs
            get() =
                WindowInspector
                    .getGlobalWindowViews()
                    .filter { it.context.activity() === controller.get() }
                    .also { check(it.isNotEmpty()) { "no dialog is open" } }
    }

    @Test
    fun an_activity_that_stops_hides_nothing_of_another_one() {
        val (older, newer) = Visit(Cover.CLEAR) to Visit(Cover.CLEAR)
        settle()
        assertTrue(older.shown && newer.shown)

        for ((leaves, stays) in listOf(older to newer, newer to older)) {
            leaves.controller.pause().stop()
            settle()
            assertFalse(leaves.shown)
            assertTrue("the other one was hidden", stays.shown)

            leaves.controller
                .restart()
                .start()
                .resume()
            settle()
            assertTrue(leaves.shown && stays.shown)
        }
    }

    @Test
    fun a_dialog_of_the_cover_is_back_after_a_return_that_is_still_locked() {
        covers = ShellCovers(locked = { Dialog(onDismissRequest = {}) { Text(QUESTION) } })
        open(Cover.LOCKED)
        assertEquals(listOf(QUESTION), shownTexts())
        leave()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.LOCKED)
        assertEquals(listOf(QUESTION), shownTexts())
    }

    @Test
    fun with_the_lock_off_a_return_waits_for_nothing() {
        fixture.app.current = NAV
        show()
        openDialog()
        controller.pause().stop()
        assertTrue(SCREEN in shownTexts())
        now = at(BACK, AppState.FOREGROUND)
        controller.restart().start().resume()
        settle()

        assertTrue(SCREEN in shownTexts())
        assertTrue(DIALOG in shownTexts())
    }

    @Test
    fun what_is_opened_after_a_return_that_locked_shows_after_the_unlock() {
        open()
        leave()
        comeBack()
        tell(Cover.LOCKED)
        fixture.shell.open(Destination.BookDetails(BOOK))
        settle()
        assertEquals(listOf(COVER), shownTexts())

        tell(Cover.CLEAR)
        assertTrue("screen BookDetails 0" in shownTexts())
    }

    /** The app lock page is open when its switch turns the lock on, so the cover waits for a return. */
    @Test
    fun a_lock_that_is_turned_on_covers_nothing_until_a_return() {
        fixture.app.current = NAV
        show()
        openDialog()
        frames.clear()
        tell(Cover.CLEAR)
        assertTrue(SCREEN in shownTexts())
        assertTrue(DIALOG in shownTexts())
        assertTrue("something was hidden", frames.all { SCREEN in it && COVER !in it })
        assertTrue(gate.clear)

        leave()
        comeBack()
        assertNothingOfTheApp()
        tell(Cover.LOCKED)
        assertEquals(listOf(COVER), shownTexts())
    }

    /** The value is stored on a thread of the core, so the app can be left between its prompt and the news of it. */
    @Test
    fun a_lock_that_is_told_on_after_leaving_holds_the_next_return_back() {
        for (answer in listOf(Cover.LOCKED, Cover.CLEAR)) {
            fixture.app.current = NAV
            show()
            openDialog()
            // It stops with the lock off and is told of the lock only then.
            leave()
            comeBack()
            assertNothingOfTheApp()

            tell(answer)
            val locked = answer == Cover.LOCKED
            assertEquals(locked, COVER in shownTexts())
            assertEquals(!locked, SCREEN in shownTexts() && DIALOG in shownTexts())
            assertEquals("a frame of the other one", !locked, frames.any { SCREEN in it })
            tell(Cover.CLEAR, CoverBasis.LockOff)
        }
    }

    /** The prompt of a change on the app lock page at most pauses the Activity under it. */
    @Test
    fun a_system_prompt_over_the_app_is_no_leaving() {
        open()
        openDialog()
        val composed = fixture.screens.entered.toList()
        frames.clear()
        controller.pause()
        settle()
        assertTrue(SCREEN in shownTexts())
        // The change that turned the lock off.
        tell(Cover.CLEAR, CoverBasis.LockOff)
        controller.resume()
        settle()

        assertTrue(DIALOG in shownTexts())
        assertTrue("something was hidden", frames.all { SCREEN in it && COVER !in it })
        assertEquals("nothing was composed anew", composed, fixture.screens.entered)
    }

    private companion object {
        const val COVER = "lock cover"
        const val SHEET = "sheet Home"
        const val QUESTION = "question of the cover"
        const val SCREEN = "screen Home"
        const val DIALOG = "dialog Home"
        const val LEFT = 1_000
        const val BACK = 90_000
    }
}
