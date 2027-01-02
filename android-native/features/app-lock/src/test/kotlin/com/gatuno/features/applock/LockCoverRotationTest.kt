package com.gatuno.features.applock

import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import com.gatuno.core.ffi.UnlockException
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The cover on an Activity that is made again, as a rotation does (`LOCK-C2`). */
@RunWith(RobolectricTestRunner::class)
class LockCoverRotationTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val app = ScriptedLock()

    private fun show() {
        rule.runOnUiThread { rule.activity.setContent { GatunoTheme(ThemeChoice.Dark, true) { LockCover(app.core) } } }
        rule.waitForIdle()
    }

    private fun rotate() {
        val before = rule.activity
        rule.activityRule.scenario.recreate()
        assertNotSame(before, rule.activity)
        show()
    }

    @Test
    fun `a rotation sends no second request, with the prompt open and after it was closed`() {
        show()
        assertEquals(1, app.unlocks.size)
        rotate()
        assertEquals(1, app.unlocks.size)

        rule.runOnUiThread { app.failUnlock(UnlockException.Cancelled()) }
        rule.waitForIdle()
        rotate()
        rule.onNodeWithText(stringRes(R.string.app_lock_app_lock_error_cancelled)).assertIsDisplayed()
        assertEquals(1, app.unlocks.size)
    }
}
