package com.gatuno.app.shell

import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.app.ComposeHostRule
import com.gatuno.app.R
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockChoicesListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAppLock
import com.gatuno.testing.fakes.FakeSubscription
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** An `app-lock` object whose choices the test drives like Rust; they start as replaced. */
internal class ReplacedChoices : FakeAppLock() {
    private var current = LockChoices.REPLACED
    private val listeners = mutableListOf<LockChoicesListener>()

    override fun subscribeChoices(listener: LockChoicesListener): Subscription {
        listeners += listener
        listener.value(current)
        return FakeSubscription()
    }

    fun tell(next: LockChoices) {
        current = next
        listeners.forEach { it.value(next) }
    }
}

/** The notice after an unlock that choices of the app lock went back to their defaults (#980). */
@RunWith(RobolectricTestRunner::class)
internal class LockChoicesNoticeTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val lock = ReplacedChoices()
    private val core = FakeCore().apply { appLock = lock }
    private val requests = OpenRequests()

    /** Whether the tab area is composed: it is not under the lock cover. */
    private var shown by mutableStateOf(true)

    @Before
    fun newProcess() {
        LockChoicesAnswer.given = false
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                if (shown) LockChoicesNotice(core, requests)
            }
        }
        rule.waitForIdle()
    }

    private fun message() = rule.onNode(hasText(stringRes(R.string.app_shell_lock_choices_replaced)))

    private fun change(action: () -> Unit) {
        rule.runOnUiThread(action)
        rule.waitForIdle()
    }

    private fun lockAndUnlock() {
        change { shown = false }
        change { shown = true }
    }

    @Test
    fun it_is_announced_and_leads_to_the_page_of_the_lock() {
        val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        message().assert(hasAnyAncestor(live))

        rule.onNode(hasText(stringRes(R.string.app_shell_lock_choices_review))).performClick()
        rule.waitForIdle()

        assertEquals(Destination.AppLock, requests.asked)
        message().assertDoesNotExist()
    }

    @Test
    fun one_that_was_not_answered_comes_back_after_the_next_unlock() {
        lockAndUnlock()

        message().assertExists()
    }

    @Test
    fun one_that_was_closed_stays_closed_until_the_choices_are_lost_again() {
        rule.onNodeWithContentDescription("Dismiss").performClick()
        rule.waitForIdle()
        assertNull(requests.asked)
        lockAndUnlock()
        message().assertDoesNotExist()

        change { lock.tell(LockChoices.KEPT) }
        change { lock.tell(LockChoices.REPLACED) }
        message().assertExists()
    }

    @Test
    fun it_goes_when_the_page_of_the_lock_said_it() {
        change { lock.tell(LockChoices.KEPT) }

        message().assertDoesNotExist()
    }
}

/** Where the shell says it: in the tab area, from where it opens the page of the lock. */
@RunWith(RobolectricTestRunner::class)
internal class ShellLockChoicesTest : ShellTest() {
    private fun show() {
        LockChoicesAnswer.given = false
        (fixture.core as FakeCore).appLock = ReplacedChoices()
        val covers = ShellOptions(ShellCovers(locked = { Text("lock cover") }))
        compose.runOnUiThread {
            compose.activity.setContent { fixture.Shell(ShellFixture.COMPACT, options = covers) }
        }
        compose.waitForIdle()
    }

    private fun notice() = compose.onNodeWithText(stringRes(R.string.app_shell_lock_choices_replaced))

    @Test
    fun it_is_said_after_the_unlock_and_opens_the_page_of_the_lock() {
        app.current = NAV.copy(cover = Cover.LOCKED)
        show()
        notice().assertDoesNotExist()

        tell(NAV)
        notice().assertIsDisplayed()
        compose.onNodeWithText(stringRes(R.string.app_shell_lock_choices_review)).performClick()
        compose.waitForIdle()

        screen("AppLock").assertIsDisplayed()
    }

    @Test
    fun it_is_said_beside_the_rail_too() {
        (fixture.core as FakeCore).appLock = ReplacedChoices()
        LockChoicesAnswer.given = false
        compose.runOnUiThread {
            compose.activity.setContent { fixture.Shell(ShellFixture.WIDE) }
        }
        compose.waitForIdle()

        notice().assertIsDisplayed()
    }
}
