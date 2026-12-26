package com.gatuno.features.home

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Context
import android.view.accessibility.AccessibilityManager
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.down
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.up
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.features.home.components.ADVANCE_DURATION_MS
import com.gatuno.features.home.components.ADVANCE_INTERVAL_MS
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.util.Timer
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.schedule

private const val SLACK = 100L

/** Real time, not the test clock: far more than a test needs, far less than CI waits. */
private const val SPIN_LIMIT_MS = 15_000L

/** The animation scale of the system, as `Remove animations` sets it to 0. */
private class SystemMotion : MotionDurationScale {
    override var scaleFactor = 1f
}

/** The carousel: its timer (`HOME-C3`, `HOME-C4`, `HOME-G2`) and what it says (`HOME-G5`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class FeaturedCarouselTest {
    private val motion = SystemMotion()

    @get:Rule
    val rule = createComposeRule(motion)

    private val fixture = HomeFixture()

    @Before
    fun manualClock() {
        rule.mainClock.autoAdvance = false
    }

    private fun show(fixture: HomeFixture = this.fixture) {
        fixture.show(rule)
        pass(SLACK)
    }

    /** A change made by the test is seen at the end of a pass, so a test passes [SLACK] after one. */
    private fun pass(millis: Long) {
        rule.mainClock.advanceTimeBy(millis)
        rule.waitForIdle()
    }

    /** One interval and the animation that ends it. */
    private fun passOneStep() = pass(ADVANCE_INTERVAL_MS + ADVANCE_DURATION_MS + SLACK)

    private fun assertSlide(
        number: Int,
        count: Int = 3,
    ) {
        rule.onNodeWithContentDescription(text(R.string.home_home_indicator, number, count)).assertIsDisplayed()
        rule
            .onNode(isHeading() and hasContentDescription(title(number, count)))
            .assertIsDisplayed()
    }

    private fun title(
        number: Int,
        count: Int = 3,
    ) = text(R.string.home_home_featured_slide, number, count, "Book $number")

    private fun assertStays() {
        passOneStep()
        passOneStep()
        assertSlide(1)
    }

    @Test
    fun `it advances every 8 seconds and wraps around`() {
        show()
        assertSlide(1)

        pass(ADVANCE_INTERVAL_MS - 2 * SLACK)
        assertSlide(1)
        pass(ADVANCE_DURATION_MS + 3 * SLACK)
        assertSlide(2)
        passOneStep()
        assertSlide(3)
        passOneStep()
        assertSlide(1)
    }

    @Test
    fun `the advance takes 800 ms`() {
        show()

        pass(ADVANCE_INTERVAL_MS + ADVANCE_DURATION_MS / 2 - SLACK)

        // Half way both slides are in the pager.
        rule.onNodeWithContentDescription(title(1)).assertExists()
        rule.onNodeWithContentDescription(title(2)).assertExists()
        pass(ADVANCE_DURATION_MS / 2 + 2 * SLACK)
        rule.onNodeWithContentDescription(title(1)).assertDoesNotExist()
    }

    @Test
    fun `a manual page change restarts the interval`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        rule.onNodeWithContentDescription(title(1)).performTouchInput { swipeLeft() }
        pass(1_500)
        assertSlide(2)
        pass(ADVANCE_INTERVAL_MS - 2_000)
        assertSlide(2)
        pass(2_500)
        assertSlide(3)
    }

    @Test
    fun `it stays while a finger is on it and goes on after a full interval`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        rule.onNodeWithContentDescription(title(1)).performTouchInput { down(center) }
        assertStays()
        rule.onNodeWithContentDescription(title(1)).performTouchInput { up() }
        pass(SLACK)
        pass(ADVANCE_INTERVAL_MS - 1_000)
        assertSlide(1)
        pass(1_000L + ADVANCE_DURATION_MS + SLACK)
        assertSlide(2)
    }

    @Test
    fun `it stays while the home is hidden and goes on after a full interval`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        fixture.lifecycle.move(Lifecycle.State.CREATED)
        assertStays()
        fixture.lifecycle.move(Lifecycle.State.RESUMED)
        pass(SLACK)
        pass(ADVANCE_INTERVAL_MS - 1_000)
        assertSlide(1)
        pass(1_000L + ADVANCE_DURATION_MS + SLACK)
        assertSlide(2)
    }

    @Test
    fun `a pause in the middle of an advance does not leave it between two slides`() {
        show()
        pass(ADVANCE_INTERVAL_MS + ADVANCE_DURATION_MS / 2 - SLACK)

        fixture.lifecycle.move(Lifecycle.State.CREATED)
        pass(1_000)

        rule.onAllNodes(isHeading() and hasContentDescription("Featured", substring = true)).assertCountEquals(1)
    }

    /**
     * Runs [block], and fails when the main thread spins in it. A spin leaves no thread to a timeout
     * of JUnit or of the rule, so another thread ends the effects.
     */
    private fun withoutSpinning(block: () -> Unit) {
        val spun = AtomicBoolean()
        val timer = Timer(true)
        timer.schedule(SPIN_LIMIT_MS) {
            spun.set(true)
            fixture.effects.cancel()
        }
        val outcome = runCatching(block)
        timer.cancel()
        assertFalse("an effect of the carousel kept the main thread", spun.get())
        outcome.getOrThrow()
    }

    /** Shows the home and stops the clock half way the first advance, between two slides. */
    private fun showHalfWay() {
        show()
        pass(ADVANCE_INTERVAL_MS + ADVANCE_DURATION_MS / 2 - SLACK)
        rule.onNodeWithContentDescription(title(1)).assertExists()
        rule.onNodeWithContentDescription(title(2)).assertExists()
    }

    private val carousel get() = rule.onNodeWithContentDescription(title(1))

    private val slides get() = rule.onAllNodes(isHeading() and hasContentDescription("Featured", substring = true))

    private fun assertLinedUp() {
        slides.assertCountEquals(1)
    }

    /** From a carousel that was just let go: lined up, on a slide for a full interval, then on the next. */
    private fun assertGoesOnAfterAFullInterval() {
        pass(ADVANCE_INTERVAL_MS - SLACK)
        assertLinedUp()
        val at = if (rule.onAllNodesWithContentDescription(title(1)).fetchSemanticsNodes().isEmpty()) 2 else 1
        assertSlide(at)
        // The slide lines up first, and the interval is counted from there.
        pass(2_000L + ADVANCE_DURATION_MS)
        assertSlide(at + 1)
    }

    @Test
    fun `a finger that lands in the middle of an advance and does not move holds it`() =
        withoutSpinning {
            showHalfWay()

            carousel.performTouchInput { down(center) }
            passOneStep()
            passOneStep()
            carousel.performTouchInput { up() }

            assertGoesOnAfterAFullInterval()
        }

    @Test
    fun `a finger that lands in the middle of an advance and leaves in the same frame does not stop it`() =
        withoutSpinning {
            showHalfWay()

            carousel.performTouchInput {
                down(center)
                up()
            }

            assertGoesOnAfterAFullInterval()
        }

    @Test
    fun `a finger that lands in the middle of an advance while the books change holds it`() =
        withoutSpinning {
            showHalfWay()

            carousel.performTouchInput { down(center) }
            fixture.screen.script.state = ready().copy(featured = shown(book(1), book(2)))
            pass(1_000)
            slides.onFirst().performTouchInput { up() }
            pass(1_000)

            assertLinedUp()
        }

    @Test
    fun `a touch while a carousel that stopped lines up does not leave it between two slides`() =
        withoutSpinning {
            showHalfWay()

            services.setTouchExplorationEnabled(true)
            pass(32)
            rule.onNodeWithContentDescription(title(2)).assertExists()
            carousel.performTouchInput {
                down(center)
                up()
            }
            pass(1_000)

            assertLinedUp()
        }

    @Test
    fun `it stays when animations are off`() {
        motion.scaleFactor = 0f
        show()

        assertStays()
    }

    @Test
    fun `it stays while a screen reader is on and goes on when it is turned off`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val reader = shadowOf(context.getSystemService(AccessibilityManager::class.java))
        reader.setTouchExplorationEnabled(true)
        show()
        assertStays()

        reader.setTouchExplorationEnabled(false)
        pass(SLACK)
        passOneStep()
        assertSlide(2)
    }

    private val services =
        shadowOf(
            ApplicationProvider
                .getApplicationContext<Context>()
                .getSystemService(AccessibilityManager::class.java),
        )

    private val switch =
        AccessibilityServiceInfo().apply { flags = AccessibilityServiceInfo.FLAG_REQUEST_FILTER_KEY_EVENTS }

    @Test
    fun `it stays while a switch is on and goes on when the person comes back without it`() {
        services.setEnabledAccessibilityServiceList(listOf(switch))
        show()
        assertStays()

        fixture.lifecycle.move(Lifecycle.State.CREATED)
        pass(SLACK)
        services.setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
        fixture.lifecycle.move(Lifecycle.State.RESUMED)
        pass(SLACK)
        passOneStep()
        assertSlide(2)
    }

    @Test
    fun `it stops when a switch is turned on over the home and goes on when it is turned off`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        services.setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo(), switch))
        pass(SLACK)
        assertStays()

        services.setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
        pass(SLACK)
        passOneStep()
        assertSlide(2)
    }

    @Test
    fun `it goes on when a service that needs no stop is turned on over the home`() {
        show()

        services.setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
        pass(SLACK)
        passOneStep()

        assertSlide(2)
    }

    @Test
    fun `it stops when a screen reader is turned on over the home`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        services.setTouchExplorationEnabled(true)
        pass(SLACK)

        assertStays()
    }

    @Test
    fun `it stays while the focus of a keyboard is in it and goes on after a full interval`() {
        show()
        pass(ADVANCE_INTERVAL_MS - 1_000)

        InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
        rule.onNode(button(text(R.string.home_home_featured_read_now))).requestFocus()
        pass(SLACK)
        rule.onNode(button(text(R.string.home_home_featured_read_now))).assertIsFocused()
        assertStays()

        rule.runOnIdle { fixture.focus.clearFocus() }
        pass(SLACK)
        pass(ADVANCE_INTERVAL_MS - 1_000)
        assertSlide(1)
        pass(1_000L + ADVANCE_DURATION_MS + SLACK)
        assertSlide(2)
    }

    @Test
    fun `a refresh that moves the book of the slide keeps the slide on it`() {
        show()
        passOneStep()
        assertSlide(2)

        fixture.screen.script.state = ready().copy(featured = shown(book(4), book(1), book(2), book(3)))
        pass(SLACK)

        rule.onNodeWithContentDescription(text(R.string.home_home_indicator, 3, 4)).assertIsDisplayed()
        rule
            .onNodeWithContentDescription(text(R.string.home_home_featured_slide, 3, 4, "Book 2"))
            .assertIsDisplayed()
    }

    @Test
    fun `a single slide has no indicator and does not move`() {
        show(HomeFixture(ready().copy(featured = shown(book(1)))))

        passOneStep()

        rule.onNodeWithContentDescription(title(1, count = 1)).assertIsDisplayed()
        rule.onNodeWithContentDescription(text(R.string.home_home_indicator, 1, 1)).assertDoesNotExist()
    }

    @Test
    fun `a refresh with fewer books shows a slide that exists`() {
        show()
        passOneStep()
        passOneStep()
        assertSlide(3)

        fixture.screen.script.state = ready().copy(featured = shown(book(1), book(2)))
        pass(1_000)

        assertSlide(2, count = 2)
    }

    @Test
    fun `the indicator is one label and not a button`() {
        show()

        rule
            .onNode(hasContentDescription(text(R.string.home_home_indicator, 1, 3)) and hasClickAction())
            .assertDoesNotExist()
    }
}
