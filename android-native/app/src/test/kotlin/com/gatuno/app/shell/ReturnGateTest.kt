package com.gatuno.app.shell

import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import androidx.activity.ComponentActivity
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.core.view.children
import com.gatuno.core.device.ElapsedRealtime
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.stream.navigationState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.android.controller.ActivityController
import org.robolectric.shadows.ShadowLooper
import java.util.concurrent.TimeUnit

/**
 * A return shows nothing of the app before the core said whether it locks (#431). The core is held: it
 * answers a return only when the test says so.
 */
@RunWith(RobolectricTestRunner::class)
internal class ReturnGateTest {
    private val fixture = ShellFixture()
    private val covers = ShellCovers(locked = { Text(COVER) })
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

    private fun settle() {
        val main = ShadowLooper.shadowMainLooper()
        while (!main.isIdle) {
            main.runOneTask()
            frames.add(shown())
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

    private fun texts(node: SemanticsNode): List<String> =
        node.config
            .getOrNull(SemanticsProperties.Text)
            .orEmpty()
            .map { it.text } + node.children.flatMap(::texts)

    private fun texts(view: View): List<String> =
        when {
            view.visibility != View.VISIBLE -> emptyList()
            view is RootForTest -> texts(view.semanticsOwner.unmergedRootSemanticsNode)
            view is ViewGroup -> view.children.flatMap(::texts).toList()
            else -> emptyList()
        }

    /** The texts of every window of the process that is on the screen. */
    private fun shown(): List<String> = WindowInspector.getGlobalWindowViews().flatMap(::texts)

    private fun openDialog() {
        // A menu asks for a frame all the time, so the main looper would never be idle.
        fixture.screens.dialog = true
        settle()
        assertTrue(DIALOG in shown())
    }

    private fun assertNothingOfTheApp() {
        assertEquals(emptyList<String>(), shown())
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

        assertTrue(SCREEN in shown())
        assertTrue("the dialog is back", DIALOG in shown())
        assertEquals("nothing was composed anew", composed, fixture.screens.entered)
    }

    @Test
    fun a_return_that_locks_shows_the_cover_and_no_frame_of_the_app() {
        open()
        openDialog()
        leave()
        comeBack()
        assertNothingOfTheApp()

        tell(Cover.LOCKED)

        assertEquals(listOf(COVER), shown())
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

        assertEquals(listOf(COVER), shown())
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
        assertEquals(listOf(COVER), shown())
        assertFalse(gate.clear)

        tell(Cover.CLEAR)

        assertTrue(SCREEN in shown())
        assertFalse(COVER in shown())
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
        assertTrue(DIALOG in shown())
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
        assertEquals(emptyList<String>(), shown())
        assertEquals(emptyList<String>(), fixture.screens.composed)

        tell(Cover.LOCKED)
        assertEquals(listOf(COVER), shown())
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
        assertEquals(listOf(COVER), shown())
        tell(Cover.CLEAR)
        assertTrue(DIALOG in shown())
    }

    @Test
    fun with_the_lock_off_a_return_waits_for_nothing() {
        fixture.app.current = NAV
        show()
        openDialog()
        controller.pause().stop()
        assertTrue(SCREEN in shown())
        now = at(BACK, AppState.FOREGROUND)
        controller.restart().start().resume()
        settle()

        assertTrue(SCREEN in shown())
        assertTrue(DIALOG in shown())
    }

    @Test
    fun what_is_opened_after_a_return_that_locked_shows_after_the_unlock() {
        open()
        leave()
        comeBack()
        tell(Cover.LOCKED)
        fixture.shell.open(Destination.BookDetails(BOOK))
        settle()
        assertEquals(listOf(COVER), shown())

        tell(Cover.CLEAR)
        assertTrue("screen BookDetails 0" in shown())
    }

    private companion object {
        const val COVER = "lock cover"
        const val SCREEN = "screen Home"
        const val DIALOG = "dialog Home"
        const val LEFT = 1_000
        const val BACK = 90_000
    }
}
