package com.gatuno.features.applock

import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.ffi.ResetException
import com.gatuno.core.ffi.UnlockAccepts
import com.gatuno.core.ffi.UnlockException
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.featureapi.unfinished.Unfinished
import com.gatuno.testing.assertClosesItsHandles
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** When the cover asks, what it makes of each answer, and what it carries from one lock to the next. */
@RunWith(RobolectricTestRunner::class)
class LockCoverViewModelTest {
    private val app = ScriptedLock()
    private val model = LockCoverViewModel(app.core, screenInputsOf(AppLockRoute)).also { settle() }
    private val now get() = model.state.value

    private fun settle() = ShadowLooper.idleMainLooper()

    private fun act(block: () -> Unit) {
        block()
        settle()
    }

    /** The cover is shown on a resumed Activity until the answer is cancelled. */
    private fun resume(): Job = CoroutineScope(Dispatchers.Main).launch { model.whileResumed() }.also { settle() }

    private fun pause(shown: Job) = act { shown.cancel() }

    private fun cannotPrompt(failure: UnlockException = UnlockException.NoScreenLock()) =
        act { app.failUnlock(failure, LockStatus.LOCKED_CANNOT_PROMPT) }

    /** A restart of the app (#924) waits for running work, and a prompt on screen is none. */
    @Test
    fun `neither the status stream nor an unlock that waits for the user holds work back`() {
        Unfinished.forget()
        val model = LockCoverViewModel(app.core, screenInputsOf(AppLockRoute)).also { settle() }
        assertTrue(Unfinished.idle)

        act { model.unlock() }

        assertEquals(1, app.unlocks.size)
        assertTrue(Unfinished.idle)
    }

    @Test
    fun `nothing is asked before the Activity is resumed, then once`() {
        assertEquals(0, app.unlocks.size)

        val shown = resume()
        assertEquals(1, app.unlocks.size)
        assertEquals(CoverCommand.Unlock, now.running)

        // A rotation: the new Activity shows the cover again, the request is still open.
        pause(shown)
        resume()
        assertEquals(1, app.unlocks.size)
    }

    @Test
    fun `a prompt the user closed is not asked for again until a tap`() {
        val shown = resume()
        act { app.failUnlock(UnlockException.Cancelled()) }
        repeat(3) { pause(resume()) }
        pause(shown)
        resume()
        assertEquals(1, app.unlocks.size)
        assertEquals(CoverMessage.Cancelled, now.message)
        assertEquals(UnlockLabel.TryAgain, now.unlockLabel)

        act { model.unlock() }
        assertEquals(2, app.unlocks.size)
        assertNull("the next attempt clears the last failure", now.message)
        assertEquals(UnlockLabel.TryAgain, now.unlockLabel)
    }

    @Test
    fun `a request that showed no prompt says nothing and is sent again on the next resume`() {
        val shown = resume()
        act { app.failUnlock(UnlockException.NoUi()) }
        assertEquals(1, app.unlocks.size)
        assertNull(now.message)
        assertNull(now.running)
        assertEquals(UnlockLabel.Unlock, now.unlockLabel)

        pause(shown)
        resume()
        assertEquals(2, app.unlocks.size)
    }

    @Test
    fun `a second tap while the prompt is open sends nothing`() {
        resume()
        act { model.unlock() }
        act { model.askReset() }
        act { model.confirmReset() }
        assertEquals(1, app.unlocks.size)
        assertEquals(0, app.resets.size)
    }

    @Test
    fun `the next lock starts with no message and asks once more`() {
        val shown = resume()
        act { app.failUnlock(UnlockException.Failed()) }
        act { model.unlock() }
        act {
            app.tell(LockStatus.UNLOCKED)
            app.unlocks.last().complete(Unit)
        }
        pause(shown)
        assertEquals(LockCoverState(), now)

        act { app.tell(LockStatus.LOCKED) }
        assertEquals(2, app.unlocks.size)
        resume()
        assertEquals(3, app.unlocks.size)
    }

    @Test
    fun `an answer to a request of an earlier lock is dropped`() {
        resume()
        act { app.tell(LockStatus.UNLOCKED) }
        act { app.tell(LockStatus.LOCKED) }
        act { app.unlocks.first().completeExceptionally(UnlockException.Failed()) }
        assertNull(now.message)
    }

    @Test
    fun `the reset is there in the cannot prompt state and goes with it`() {
        resume()
        assertEquals(ResetOffer.None, now.reset)
        cannotPrompt()
        assertEquals(ResetOffer.Offered, now.reset)
        assertEquals("the reason came with the request", 1, app.unlocks.size)

        // The user sets a screen lock and closes the prompt that it then allows.
        act { model.askReset() }
        act { app.tell(LockStatus.LOCKED) }
        assertEquals(ResetOffer.None, now.reset)
        act { model.confirmReset() }
        assertEquals(0, app.resets.size)
    }

    @Test
    fun `a cannot prompt state the cover did not ask for is asked about once`() {
        val shown = resume()
        act { app.failUnlock(UnlockException.Cancelled()) }
        pause(shown)
        // The screen lock was removed while the app was away, and the prompt of the lock state found it.
        act { app.tell(LockStatus.LOCKED_CANNOT_PROMPT) }
        assertEquals("nothing is asked while no prompt can show", 1, app.unlocks.size)

        resume()
        assertEquals(2, app.unlocks.size)
        cannotPrompt()
        assertEquals(CoverMessage.CannotPrompt.NoScreenLock, now.message)
        act { app.tell(LockStatus.LOCKED_CANNOT_PROMPT) }
        assertEquals(2, app.unlocks.size)
    }

    @Test
    fun `each return asks again while the reset is offered, and a prompt that runs takes the reset away`() {
        val shown = resume()
        cannotPrompt()
        pause(shown)
        val again = resume()
        assertEquals(2, app.unlocks.size)
        cannotPrompt()
        assertEquals("no second request in one visit", 2, app.unlocks.size)
        pause(again)

        // Back from the settings with a screen lock: the prompt opens and the user closes it.
        resume()
        assertEquals(3, app.unlocks.size)
        act { app.failUnlock(UnlockException.Cancelled()) }
        assertEquals(ResetOffer.None, now.reset)
        pause(resume())
        assertEquals(3, app.unlocks.size)
    }

    @Test
    fun `one confirmed reset sends one command and nothing else until it ends`() {
        val shown = resume()
        cannotPrompt()
        act { model.confirmReset() }
        assertEquals(1, app.resets.size)

        act { model.confirmReset() }
        act { model.askReset() }
        act { model.unlock() }
        pause(shown)
        resume()
        assertEquals(1, app.resets.size)
        assertEquals(1, app.unlocks.size)
        assertEquals(CoverCommand.Reset, now.running)
        assertEquals("the message stays", CoverMessage.CannotPrompt.NoScreenLock, now.message)
        assertEquals(ResetOffer.Offered, now.reset)
    }

    @Test
    fun `a failed reset says why and can be sent again`() {
        val failures =
            mapOf(
                ResetException.SessionMayRemain() to CoverMessage.SessionMayRemain,
                ResetException.ValuesNotWritten() to CoverMessage.LockStaysOn,
                ResetException.Shared(ErrorCode.ChangingServer()) to CoverMessage.Shared(ErrorCode.ChangingServer()),
                // Nothing to say: a prompt can run again. The message of before stays.
                ResetException.NotCannotPrompt() to null,
            )
        resume()
        cannotPrompt()
        for ((failure, message) in failures) {
            val before = now.message
            act { model.confirmReset() }
            act { app.resets.last().completeExceptionally(failure) }
            assertEquals((message ?: before)?.messageRes(), now.message?.messageRes())
            assertNull(now.running)
            assertEquals(ResetOffer.Offered, now.reset)
        }
        assertEquals(failures.size, app.resets.size)
        assertEquals("a failed reset asks for no prompt", 1, app.unlocks.size)
    }

    @Test
    fun `the wording follows what an unlock takes`() {
        assertEquals(UnlockProof.DeviceCredential, now.proof)
        // The values were unreadable at first; the request read them again.
        app.accepts = UnlockAccepts.BIOMETRIC_ONLY
        resume()
        act { app.failUnlock(UnlockException.Cancelled()) }
        assertEquals(UnlockProof.BiometricOnly, now.proof)
    }

    @Test
    fun `it leaves nothing open`() = assertClosesItsHandles(model)
}
