package com.gatuno.features.library

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.core.ffi.DownloadsAttention
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The longest button of a card fits on one line, beside the texts or under them. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LibraryCardsTest {
    @get:Rule
    val rule = createComposeRule()

    private val button = hasText("Tentar novamente (2)") and hasClickAction()

    /** Shows what failed, and answers whether the button is under the texts. */
    private fun isStacked(window: Dp): Boolean {
        val failed = DownloadsAttention(2u, 1u, "Hikari no Kanata", BookDetailsDownloadFailure.TIMED_OUT)
        LibraryFixture(loaded(content(book(1), attention = failed))).show(rule)
        rule.onNode(button).assertIsDisplayed()
        val action = rule.onNode(button).getUnclippedBoundsInRoot()
        val label = rule.onNode(hasText("Tentar novamente (2)"), useUnmergedTree = true).getUnclippedBoundsInRoot()
        val texts = rule.onNodeWithText("2 capítulos falharam").getUnclippedBoundsInRoot()
        assertTrue("$action", action.left >= 16.dp && action.right <= window - 16.dp)
        assertTrue(
            "one line: $label",
            label.height < 20.dp *
                RuntimeEnvironment
                    .getApplication()
                    .resources.configuration.fontScale,
        )
        assertTrue("$texts", texts.width >= 100.dp)
        return action.top >= texts.bottom
    }

    @Test
    @Config(qualifiers = "pt-w393dp-h1200dp")
    fun `beside the texts on a phone`() = assertEquals(false, isStacked(393.dp))

    @Test
    @Config(qualifiers = "pt-w320dp-h1200dp")
    fun `under them on a narrow phone`() = assertEquals(true, isStacked(320.dp))

    @Test
    @Config(qualifiers = "pt-w320dp-h2000dp")
    fun `under them with text at 200 percent`() {
        RuntimeEnvironment.setFontScale(2f)
        assertEquals(true, isStacked(320.dp))
    }
}
