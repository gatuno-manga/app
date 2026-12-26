package com.gatuno.features.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import com.gatuno.featureapi.PanePlacement
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The licences inside the about page (#894). */
@RunWith(RobolectricTestRunner::class)
class LicencesPageTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val page = AboutFixture()

    private fun openList() {
        page.show(rule)
        rule.tap(R.string.settings_licences_title)
    }

    private fun scrollTo(name: String) = rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(name))

    private fun openRing() {
        openList()
        scrollTo("ring")
        rule.onNodeWithText("ring").performClick()
        rule.waitForIdle()
    }

    private fun arrow() = rule.onNodeWithContentDescription(stringRes(DesignR.string.page_back))

    private fun systemBack() {
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
    }

    @Test
    fun `each row is one button with the version and the licence, under the heading of its group`() {
        openList()

        val button = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
        rule.onNode(hasText("androidx.core:core") and hasText("1.17.0 · Apache-2.0")).assert(button)
        // A font has no version, so the line is the licence alone.
        rule.onNode(hasText("Lexend") and hasText("OFL-1.1")).assert(button)
        for (group in listOf("Fonts and icons", "Android libraries", "Rust libraries")) {
            rule.onNode(hasText(group) and isHeading()).assertExists()
        }
    }

    @Test
    fun `only the rows on the screen are composed`() {
        openList()

        val composed = rule.onAllNodes(hasClickAction() and hasText("crate-", substring = true)).fetchSemanticsNodes()
        assertTrue("${composed.size} rows", composed.size in 1..40)
    }

    @Test
    fun `a licence shows every paragraph of all its texts`() {
        openRing()

        rule.onNode(hasText("ring") and isHeading()).assertIsDisplayed()
        rule.onNodeWithText("https://crates.io/crates/ring/0.17.14").assertIsDisplayed()
        for (paragraph in listOf("First paragraph", "Second paragraph", "The other text")) {
            rule.onNodeWithText(paragraph).assertIsDisplayed()
        }
    }

    @Test
    fun `back goes from the text to the row it came from, then to the about page`() {
        openRing()

        systemBack()
        rule.onNodeWithText("ring").assertIsDisplayed().assert(hasClickAction())

        systemBack()
        rule.onNodeWithText(stringRes(R.string.settings_source_title)).assertExists()
        assertEquals(0, page.backs)
    }

    @Test
    fun `the arrow of the bar goes back inside the page`() {
        openRing()

        arrow().performClick()
        rule.onNodeWithText("ring").assert(hasClickAction())
        arrow().performClick()

        rule.onNodeWithText(stringRes(R.string.settings_source_title)).assertExists()
        assertEquals(0, page.backs)
    }

    @Test
    fun `in a pane the licences have a heading and an arrow of their own`() {
        page.pane = PanePlacement.DetailPane
        openList()

        rule.onNode(hasText(stringRes(R.string.settings_licences_bar)) and isHeading()).assertIsDisplayed()
        arrow().performClick()

        rule.onNode(hasText(stringRes(R.string.settings_about_title)) and isHeading()).assertIsDisplayed()
        arrow().assertDoesNotExist()
    }

    @Test
    fun `the page is there while the licences are read, and back works`() {
        val slow = CompletableDeferred<Licences>()
        page.licences = LicenceSource { slow.await() }
        openList()
        arrow().assertIsDisplayed()

        slow.complete(someLicences)
        rule.waitForIdle()

        rule.onNodeWithText("Lexend").assertIsDisplayed()
    }

    @Test
    fun `an open licence is still open after the page is recreated`() {
        val restored = StateRestorationTester(rule)
        restored.setContent { page.Content() }
        rule.waitForIdle()
        rule.tap(R.string.settings_licences_title)
        rule.onNodeWithText("Lexend").performClick()

        restored.emulateSavedInstanceStateRestore()

        rule.onNodeWithText("Font terms").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `in Portuguese the pages and the groups have their names`() {
        openList()

        for (text in listOf("Fontes e ícones", "Bibliotecas Android", "Bibliotecas Rust")) {
            rule.onNode(hasText(text) and isHeading()).assertExists()
        }
        rule.onNodeWithText("Lexend").performClick()
        rule.onNodeWithText("Licença").assertIsDisplayed()
    }
}
