package com.gatuno.features.applock

import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.annotation.StringRes
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.printToString
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.ffi.ResetException
import com.gatuno.core.ffi.UnlockAccepts
import com.gatuno.core.ffi.UnlockException
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.SecureWindow
import com.gatuno.testing.assertWhole
import com.gatuno.testing.layoutOf
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import com.gatuno.designsystem.R as DesignR

private val polite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
private val heading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
private val aButton = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
private val busy
    get() = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(DesignR.string.common_loading))

/** The lock cover over the fake core, as the shell shows it: on a resumed Activity (`LOCK-C6`, `LOCK-C7`). */
@RunWith(RobolectricTestRunner::class)
class LockCoverTest {
    @get:Rule
    val rule = createComposeRule()

    private lateinit var app: ScriptedLock
    private var neutral = Color.Unspecified
    private var danger = Color.Unspecified

    private fun show(lock: ScriptedLock = ScriptedLock()) {
        app = lock
        rule.setContent {
            // The hold the shell takes while the lock is on.
            SecureWindow()
            GatunoTheme(ThemeChoice.Dark, true) {
                neutral = MaterialTheme.colorScheme.onSurfaceVariant
                danger = MaterialTheme.colorScheme.error
                LockCover(app.core)
            }
        }
        rule.waitUntil { app.unlocks.isNotEmpty() }
    }

    private fun act(block: () -> Unit) {
        rule.runOnUiThread(block)
        rule.waitForIdle()
    }

    private fun fail(
        failure: UnlockException,
        status: LockStatus = LockStatus.LOCKED,
    ) = act { app.failUnlock(failure, status) }

    private fun showCannotPrompt() {
        show()
        fail(UnlockException.NoScreenLock(), LockStatus.LOCKED_CANNOT_PROMPT)
    }

    private fun button(
        @StringRes label: Int,
    ) = rule.onNode(hasText(stringRes(label)) and aButton)

    private fun assertMessage(
        @StringRes message: Int,
        color: Color,
    ) {
        val text = stringRes(message)
        rule.onNodeWithText(text).assert(polite)
        assertEquals(
            color,
            rule
                .layoutOf(text)
                .layoutInput.style.color,
        )
    }

    private fun assertNoReset() = button(R.string.app_lock_cover_reset).assertDoesNotExist()

    private fun openQuestion() {
        button(R.string.app_lock_cover_reset).performScrollTo().performClick()
        rule.onNodeWithText(stringRes(R.string.app_lock_cover_reset_title)).assertIsDisplayed().assert(heading)
        rule.onNodeWithText(stringRes(R.string.app_lock_cover_reset_text)).assertIsDisplayed()
    }

    private fun assertNoQuestion() =
        rule.onNodeWithText(stringRes(R.string.app_lock_cover_reset_title)).assertDoesNotExist()

    private fun confirm() {
        openQuestion()
        button(R.string.app_lock_cover_reset_confirm).performClick()
        rule.waitForIdle()
        assertNoQuestion()
    }

    @Test
    fun `the first show asks for the unlock once, with a busy button that keeps its name`() {
        show()

        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_locked_title)).assert(heading).assert(polite)
        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_locked_desc)).assertIsDisplayed()
        button(R.string.app_lock_app_lock_unlock_button).assertIsNotEnabled().assert(busy).performClick()
        rule.waitForIdle()
        assertEquals(1, app.unlocks.size)
        assertNoReset()
    }

    @Test
    fun `the logo says nothing to a screen reader`() {
        show()
        val tree = rule.onRoot(useUnmergedTree = true).printToString()
        assertEquals(tree, false, "ContentDescription" in tree)
    }

    @Test
    fun `a lock that takes a biometric alone does not promise the PIN`() {
        show(ScriptedLock(accepts = UnlockAccepts.BIOMETRIC_ONLY))
        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_locked_desc_biometric_only)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_locked_desc)).assertDoesNotExist()
    }

    @Test
    fun `a prompt the user closed reads neutral and the button offers to try again`() {
        show()
        fail(UnlockException.Cancelled())

        assertMessage(R.string.app_lock_app_lock_error_cancelled, neutral)
        button(R.string.app_lock_app_lock_unlock_button).assertDoesNotExist()
        button(R.string.app_lock_app_lock_retry_button).assertIsEnabled().performClick()
        rule.waitForIdle()
        assertEquals(2, app.unlocks.size)
        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_error_cancelled)).assertDoesNotExist()
    }

    @Test
    fun `each outcome that leaves the app locked has its message and no reset`() {
        val messages =
            mapOf(
                UnlockException.Failed() to R.string.app_lock_app_lock_error_failed,
                UnlockException.LockedOut() to R.string.app_lock_app_lock_error_locked_out,
                UnlockException.ValuesNotRewritten() to R.string.app_lock_cover_error_not_opened,
                UnlockException.Shared(ErrorCode.Transient()) to DesignR.string.error_code_transient,
            )
        show()
        for ((failure, message) in messages) {
            fail(failure)
            assertMessage(message, danger)
            assertNoReset()
            button(R.string.app_lock_app_lock_retry_button).performClick()
            rule.waitForIdle()
        }
    }

    @Test
    fun `each reason that no prompt can run has its message and the reset`() {
        val messages =
            mapOf(
                UnlockException.NoScreenLock() to R.string.app_lock_app_lock_error_no_credentials,
                UnlockException.NoBiometricsEnrolled() to R.string.app_lock_app_lock_error_no_biometrics,
                UnlockException.NoSensor() to R.string.app_lock_app_lock_error_no_biometric_hardware,
                UnlockException.Unavailable() to R.string.app_lock_app_lock_error_unavailable,
            )
        show()
        for ((failure, message) in messages) {
            fail(failure, LockStatus.LOCKED_CANNOT_PROMPT)
            assertMessage(message, danger)
            button(R.string.app_lock_cover_reset).assertIsEnabled()
            button(R.string.app_lock_app_lock_retry_button).performClick()
            rule.waitForIdle()
        }
        assertEquals(messages.size + 1, app.unlocks.size)
    }

    @Test
    fun `no prompt and a busy gate say nothing`() {
        show()
        for (silent in listOf(UnlockException.NoUi(), UnlockException.Busy())) {
            fail(silent)
            button(R.string.app_lock_app_lock_unlock_button).assertIsEnabled().performClick()
            rule.waitForIdle()
        }
        assertEquals(3, app.unlocks.size)
    }

    @Test
    fun `the window of the question is as secure as the one of the cover`() {
        showCannotPrompt()
        openQuestion()
        val window = checkNotNull(ShadowDialog.getLatestDialog().window)
        assertTrue(window.attributes.flags and FLAG_SECURE != 0)
    }

    @Test
    fun `cancelling the question, by its button or by back, changes nothing`() {
        showCannotPrompt()
        openQuestion()
        button(DesignR.string.common_cancel).performClick()
        rule.waitForIdle()
        assertNoQuestion()

        openQuestion()
        @Suppress("DEPRECATION") // what a back press calls on the window of the question
        act { ShadowDialog.getLatestDialog().onBackPressed() }
        assertNoQuestion()

        assertEquals(0, app.resets.size)
        button(R.string.app_lock_cover_reset).assertIsEnabled()
        button(R.string.app_lock_app_lock_retry_button).assertIsEnabled()
    }

    @Test
    fun `while the reset runs its button is busy and nothing else can be sent`() {
        showCannotPrompt()
        confirm()

        button(R.string.app_lock_cover_reset).assertIsNotEnabled().assert(busy).performClick()
        button(R.string.app_lock_app_lock_retry_button).assertIsNotEnabled().performClick()
        rule.waitForIdle()

        assertNoQuestion()
        assertEquals(1, app.resets.size)
        assertEquals(1, app.unlocks.size)
        assertMessage(R.string.app_lock_app_lock_error_no_credentials, danger)
    }

    @Test
    fun `a failed reset says why, and the reset can be tapped again`() {
        val messages =
            mapOf(
                ResetException.SessionMayRemain() to R.string.app_lock_cover_error_session_may_remain,
                ResetException.ValuesNotWritten() to R.string.app_lock_cover_error_lock_stays_on,
            )
        showCannotPrompt()
        for ((failure, message) in messages) {
            confirm()
            act { app.resets.last().completeExceptionally(failure) }
            assertMessage(message, danger)
        }
        button(R.string.app_lock_cover_reset).assertIsEnabled()
        button(R.string.app_lock_app_lock_retry_button).assertIsEnabled()
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp", fontScale = 2f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun `the longest texts are whole at the largest font on a phone`() = assertTextsAreWhole()

    @Test
    @Config(qualifiers = "pt-w844dp-h390dp-land", fontScale = 2f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun `the longest texts are whole at the largest font in landscape`() = assertTextsAreWhole()

    @Test
    @Config(qualifiers = "w320dp-h480dp", fontScale = 2f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun `the longest texts are whole at the largest font in a small window`() = assertTextsAreWhole()

    /** Every text can be scrolled to and is not cut, and the buttons of the question are on the screen. */
    private fun assertTextsAreWhole() {
        show()
        fail(UnlockException.NoBiometricsEnrolled(), LockStatus.LOCKED_CANNOT_PROMPT)
        assertScrollsTo(
            R.string.app_lock_app_lock_locked_title,
            R.string.app_lock_app_lock_locked_desc,
            R.string.app_lock_app_lock_error_no_biometrics,
        )
        for (label in listOf(R.string.app_lock_app_lock_retry_button, R.string.app_lock_cover_reset)) {
            button(label).performScrollTo()
            assertLabelIsWhole(label)
        }
        button(R.string.app_lock_cover_reset).performClick()
        rule.waitForIdle()
        assertLabelIsWhole(R.string.app_lock_cover_reset_confirm)
        assertLabelIsWhole(DesignR.string.common_cancel)
        assertScrollsTo(R.string.app_lock_cover_reset_title, R.string.app_lock_cover_reset_text)
    }

    private fun assertScrollsTo(vararg texts: Int) =
        texts.map(::stringRes).forEach { text ->
            rule.onNodeWithText(text).performScrollTo().assertIsDisplayed()
            rule.assertWhole(text)
        }

    /** The label of a button is centred in a line wider than itself, which `assertWhole` takes for a cut. */
    private fun assertLabelIsWhole(
        @StringRes label: Int,
    ) {
        button(label).assertIsDisplayed()
        val layout = rule.layoutOf(stringRes(label))
        val widest = (0 until layout.lineCount).maxOf { layout.getLineRight(it) - layout.getLineLeft(it) }
        assertTrue("$widest in ${layout.size}", widest <= layout.size.width + 1)
        assertTrue("${layout.size}", layout.multiParagraph.height <= layout.size.height + 1)
    }
}
