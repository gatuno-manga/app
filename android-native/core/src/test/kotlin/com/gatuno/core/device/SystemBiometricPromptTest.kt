package com.gatuno.core.device

import android.app.Activity
import android.app.Dialog
import android.os.Looper
import android.view.View
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.util.ReflectionHelpers
import kotlin.coroutines.CoroutineContext

/** One opened sheet: the test ends it as the system would. */
private class ScriptedSheet(
    val fallback: CredentialFallback,
    val end: (PromptOutcome) -> Unit,
) {
    var dismissed = 0
}

/** The system: it answers the check as scripted and keeps each sheet it is asked to open. */
private class ScriptedSheets : PromptSheets {
    val opened = mutableListOf<ScriptedSheet>()
    var cannot: PromptOutcome? = null
    var beforeOpen: () -> Unit = {}

    override fun whyNot(fallback: CredentialFallback): PromptOutcome? = cannot

    override fun open(
        fallback: CredentialFallback,
        onEnd: (PromptOutcome) -> Unit,
    ): OpenSheet {
        beforeOpen()
        val sheet = ScriptedSheet(fallback, onEnd)
        opened += sheet
        return OpenSheet { sheet.dismissed += 1 }
    }
}

/** The main thread, which can be held: what is sent to it waits until [release]. */
private class HeldMain(
    private val behind: CoroutineDispatcher,
) : CoroutineDispatcher() {
    private val waiting = mutableListOf<Pair<CoroutineContext, Runnable>>()
    private var held = true

    override fun dispatch(
        context: CoroutineContext,
        block: Runnable,
    ) {
        if (held) waiting += context to block else behind.dispatch(context, block)
    }

    fun release() {
        held = false
        waiting.forEach { (context, block) -> behind.dispatch(context, block) }
    }
}

@RunWith(RobolectricTestRunner::class)
class SystemBiometricPromptTest {
    private val sheets = ScriptedSheets()
    private var resumed: Activity? = null

    private fun TestScope.port(main: CoroutineDispatcher = StandardTestDispatcher(testScheduler)) =
        SystemBiometricPrompt(sheets, { resumed }, main)

    private fun activity(): ActivityController<Activity> =
        Robolectric.buildActivity(Activity::class.java).setup().also { resumed = it.get() }

    @Test
    fun theOutcomeOfTheSheetIsTheOutcomeOfTheCall() =
        runTest {
            activity()
            val port = port()
            for (outcome in PromptOutcome.entries) {
                val call = async { port.prompt(CredentialFallback.DENIED) }
                runCurrent()
                assertFalse("the call ended before the sheet did", call.isCompleted)
                sheets.opened.last().end(outcome)
                assertEquals(outcome, call.await())
            }
            assertEquals(PromptOutcome.entries.size, sheets.opened.size)
            assertEquals(setOf(CredentialFallback.DENIED), sheets.opened.map { it.fallback }.toSet())
        }

    @Test
    fun withNoResumedActivityNothingShowsAndTheOutcomeIsNoUiWhateverTheDeviceCanDo() =
        runTest {
            assertEquals(PromptOutcome.NO_UI, port().prompt(CredentialFallback.ALLOWED))
            sheets.cannot = PromptOutcome.NO_SCREEN_LOCK
            assertEquals(PromptOutcome.NO_UI, port().prompt(CredentialFallback.ALLOWED))
            assertTrue(sheets.opened.isEmpty())
        }

    @Test
    fun theActivityIsLookedUpAtEachCall() =
        runTest {
            val port = port()
            assertEquals(PromptOutcome.NO_UI, port.prompt(CredentialFallback.ALLOWED))
            activity()
            val call = async { port.prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            sheets.opened.single().end(PromptOutcome.SUCCESS)
            assertEquals(PromptOutcome.SUCCESS, call.await())
            resumed = null
            assertEquals(PromptOutcome.NO_UI, port.prompt(CredentialFallback.ALLOWED))
        }

    @Test
    fun anActivityThatPausesBeforeTheMainThreadGetsToTheCallShowsNothing() =
        runTest {
            activity()
            val main = HeldMain(StandardTestDispatcher(testScheduler))
            val call = async { port(main).prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            resumed = null
            main.release()
            assertEquals(PromptOutcome.NO_UI, call.await())
            assertTrue(sheets.opened.isEmpty())
        }

    @Test
    fun aDeviceThatCannotPromptAnswersTheReasonAndShowsNothing() =
        runTest {
            activity()
            sheets.cannot = PromptOutcome.NO_BIOMETRICS_ENROLLED
            assertEquals(PromptOutcome.NO_BIOMETRICS_ENROLLED, port().prompt(CredentialFallback.DENIED))
            assertTrue(sheets.opened.isEmpty())
        }

    @Test
    fun onlyTheFirstOutcomeOfASheetCountsAndALateSuccessNeverReachesTheNextCall() =
        runTest {
            activity()
            val port = port()
            val first = async { port.prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            val old = sheets.opened.single()
            old.end(PromptOutcome.CANCELLED)
            old.end(PromptOutcome.SUCCESS)
            assertEquals(PromptOutcome.CANCELLED, first.await())

            val second = async { port.prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            old.end(PromptOutcome.SUCCESS)
            runCurrent()
            assertFalse("a success of the older sheet ended the newer call", second.isCompleted)
            sheets.opened.last().end(PromptOutcome.FAILED)
            assertEquals(PromptOutcome.FAILED, second.await())
        }

    @Test
    fun aSheetTheSystemLostEndsAsAFailureAndTheNextCallOpensANewOne() =
        runTest {
            activity().windowFocusChanged(true)
            val port = port()
            val call = async { port.prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            advanceTimeBy(SystemBiometricPrompt.LOST_AFTER_MS)
            assertFalse(call.isCompleted)
            runCurrent()
            assertEquals(PromptOutcome.FAILED, call.await())
            assertEquals(1, sheets.opened.single().dismissed)

            val next = async { port.prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            sheets.opened.first().end(PromptOutcome.SUCCESS)
            sheets.opened.last().end(PromptOutcome.CANCELLED)
            assertEquals(PromptOutcome.CANCELLED, next.await())
        }

    /** What `ActivityController.windowFocusChanged` does, for the window of a dialog. */
    private fun focus(decor: View) {
        val root = ReflectionHelpers.callInstanceMethod<Any>(decor, "getViewRootImpl")
        ReflectionHelpers.callInstanceMethod<Unit>(
            root,
            "windowFocusChanged",
            ReflectionHelpers.ClassParameter.from(Boolean::class.javaPrimitiveType, true),
        )
        shadowOf(Looper.getMainLooper()).idle()
    }

    @Test
    fun aLostSheetEndsAlsoWhileADialogOfTheAppHasTheFocus() =
        runTest {
            val activity = activity()
            val dialog = Dialog(activity.get()).apply { show() }
            activity.windowFocusChanged(false)
            focus(requireNotNull(dialog.window).decorView)
            assertFalse("the Activity has the focus", activity.get().hasWindowFocus())
            assertTrue("the dialog has no focus", requireNotNull(dialog.window).decorView.hasWindowFocus())
            val call = async { port().prompt(CredentialFallback.ALLOWED) }
            advanceTimeBy(SystemBiometricPrompt.LOST_AFTER_MS * 2)
            assertEquals(PromptOutcome.FAILED, call.await())
        }

    @Test
    fun aSheetThatHasTheFocusStaysAsLongAsTheUserNeedsAlsoOverARecreatedActivity() =
        runTest {
            val before = activity()
            before.windowFocusChanged(false)
            val call = async { port().prompt(CredentialFallback.ALLOWED) }
            advanceTimeBy(SystemBiometricPrompt.LOST_AFTER_MS * 2)
            // The rotation: no Activity for a moment, then the new instance, still behind the sheet.
            resumed = null
            advanceTimeBy(SystemBiometricPrompt.LOOK_EVERY_MS * 2)
            activity().windowFocusChanged(false)
            advanceTimeBy(SystemBiometricPrompt.LOST_AFTER_MS * 2)
            assertFalse(call.isCompleted)
            assertEquals(0, sheets.opened.single().dismissed)
            sheets.opened.single().end(PromptOutcome.SUCCESS)
            assertEquals(PromptOutcome.SUCCESS, call.await())
        }

    @Test
    fun aCallThatIsDroppedTakesItsSheetAway() =
        runTest {
            activity()
            val call = async { port().prompt(CredentialFallback.ALLOWED) }
            runCurrent()
            call.cancelAndJoin()
            assertEquals(1, sheets.opened.single().dismissed)
        }

    @Test
    fun aSheetThatCannotBeOpenedThrowsToTheBridgeAndLeavesNothingBehind() {
        activity()
        sheets.beforeOpen = { error("the system refused") }
        val answered = CompletableDeferred<PromptOutcome>()
        assertThrows(IllegalStateException::class.java) {
            runTest { answered.complete(port().prompt(CredentialFallback.ALLOWED)) }
        }
        assertFalse(answered.isCompleted)
    }
}
