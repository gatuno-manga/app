package com.gatuno.features.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasContentDescriptionExactly
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadNetwork
import com.gatuno.core.ffi.DownloadRuleType
import com.gatuno.core.ffi.DownloadRulesPhase
import com.gatuno.core.ffi.DownloadRulesScreen
import com.gatuno.core.ffi.DownloadRulesState
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DownloadRulesRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeDownloadRulesScreen
import com.gatuno.testing.fakes.FakeScreenObject
import com.gatuno.testing.fakes.FakeSettings
import com.gatuno.testing.fakes.downloadRules
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import com.gatuno.designsystem.R as DesignR

private val TITLE = R.string.settings_settings_download_title
private val HEADING = R.string.settings_settings_download_network
private val WIFI = R.string.settings_settings_download_wifi_only
private val MOBILE = R.string.settings_settings_download_wifi_and_mobile
private val HINT = R.string.settings_settings_download_other_hint
private val NOTICE = R.string.settings_settings_download_network_notice
private val NOT_SAVED = R.string.settings_settings_download_save_error

private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val group = SemanticsMatcher.keyIsDefined(SemanticsProperties.SelectableGroup)

private val TYPES =
    listOf(
        DesignR.string.book_type_manga,
        DesignR.string.book_type_manhwa,
        DesignR.string.book_type_manhua,
        DesignR.string.book_type_book,
    )

/** The download rules page over the fake object, asserted on semantics (`SET-C8`, `DOWN-A2`). */
@RunWith(RobolectricTestRunner::class)
class DownloadRulesPageTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val screen = FakeDownloadRulesScreen()
    private val core =
        FakeCore().apply {
            settings =
                object : FakeSettings() {
                    override fun openDownloadRules(): DownloadRulesScreen = screen
                }
        }
    private var backs = 0
    private val navigator =
        object : Navigator by Navigator.None {
            override fun back() {
                backs++
            }
        }

    private fun show(
        first: DownloadRulesState = downloadRules(),
        pane: PanePlacement = PanePlacement.Page,
    ) {
        screen.script.state = first
        val page = checkNotNull(SettingsFeature().screen(Destination.DownloadRules))
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                NavHost(rememberNavController(), startDestination = DownloadRulesRoute) {
                    composable<DownloadRulesRoute> { page(ScreenContext(core, navigator = navigator, pane = pane)) }
                }
            }
        }
        rule.waitForIdle()
    }

    private fun become(state: DownloadRulesState) {
        screen.script.state = state
        rule.waitForIdle()
    }

    /** The segment [network] in the radio group named [type]. */
    private fun segment(
        type: Int,
        network: Int,
    ): SemanticsNodeInteraction {
        val named = group and hasContentDescription(stringRes(type), substring = true)
        return rule.onNode(radio and hasText(stringRes(network)) and hasAnyAncestor(named))
    }

    @Test
    fun `each book type is one radio group with its name and the saved rule chosen`() {
        show(downloadRules(DownloadRuleType.BOOK))

        rule.onAllNodes(group).assertCountEquals(5)
        TYPES.forEach { type -> rule.onNode(group and hasContentDescriptionExactly(stringRes(type))).assertExists() }
        segment(DesignR.string.book_type_book, MOBILE).assertIsSelected()
        segment(DesignR.string.book_type_manga, WIFI).assertIsSelected()
        rule.onAllNodes(radio and SemanticsMatcher.expectValue(SemanticsProperties.Selected, true)).assertCountEquals(5)
    }

    @Test
    fun `other says that it includes books with no type, once`() {
        show()

        val name = stringRes(DesignR.string.book_type_other) + ", " + stringRes(HINT)
        rule.onNode(group and hasContentDescriptionExactly(name)).assertExists()
        rule.onNodeWithText(stringRes(HINT)).assertDoesNotExist()
    }

    @Test
    fun `the section has one heading and the note can be read`() {
        show()

        rule.onNode(isHeading() and hasText(stringRes(HEADING))).assertExists()
        rule.onNodeWithText(stringRes(NOTICE)).performScrollTo().assertIsDisplayed()
    }

    @Test
    fun `a tap sends the type and the network, and the state of the object shows`() {
        show()

        segment(DesignR.string.book_type_manhua, MOBILE).performScrollTo().performClick()
        rule.waitForIdle()

        val arguments = listOf(DownloadRuleType.MANHUA, DownloadNetwork.WIFI_AND_MOBILE)
        assertEquals(listOf(FakeScreenObject.Command("choose", arguments)), screen.script.commands)
        become(downloadRules(DownloadRuleType.MANHUA))
        segment(DesignR.string.book_type_manhua, MOBILE).assertIsSelected()
    }

    @Test
    fun `the controls are disabled until the saved rules are known`() {
        show(downloadRules(phase = DownloadRulesPhase.LOADING))

        val segments = rule.onAllNodes(radio)
        segments.assertCountEquals(10)
        repeat(10) { segments[it].assertIsNotEnabled() }
        segment(DesignR.string.book_type_manga, MOBILE).performClick()
        assertTrue(screen.script.commands.isEmpty())

        become(downloadRules(DownloadRuleType.MANGA))
        repeat(10) { segments[it].assertIsEnabled() }
    }

    @Test
    fun `a failed save is announced, and again when another one fails`() {
        show()
        become(downloadRules().copy(failedSaves = 1u))
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertIsDisplayed()
        rule.onNode(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)).assertExists()

        rule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
        rule.waitForIdle()
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertDoesNotExist()

        become(downloadRules().copy(failedSaves = 2u))
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertIsDisplayed()
    }

    @Test
    fun `a failure already told is not told again by another change`() {
        show()
        become(downloadRules().copy(failedSaves = 1u))
        rule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
        become(downloadRules(DownloadRuleType.BOOK).copy(failedSaves = 1u))
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertDoesNotExist()
    }

    @Test
    fun `as a page it has its own bar and a way back`() {
        show()

        rule.onNodeWithText(stringRes(TITLE)).assertIsDisplayed()
        rule.onNode(hasContentDescription(stringRes(DesignR.string.page_back))).performClick()
        assertEquals(1, backs)
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `beside the list it draws no bar, keeps its heading and stays in its column`() {
        show(pane = PanePlacement.DetailPane)

        rule.onNode(hasContentDescription(stringRes(DesignR.string.page_back))).assertDoesNotExist()
        rule.onNodeWithText(stringRes(TITLE)).assertDoesNotExist()
        rule.onNode(isHeading() and hasText(stringRes(HEADING))).assertIsDisplayed()
        rule.onAllNodes(isHeading()).assertCountEquals(1)
        val manga = group and hasContentDescriptionExactly(stringRes(DesignR.string.book_type_manga))
        val width = rule.onNode(manga).getUnclippedBoundsInRoot().width
        assertEquals(432f, width.value, 1f)
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Config(qualifiers = "pt-w320dp-h480dp", fontScale = 2f)
    fun `with a large font on a small phone no name is cut and every control is reached`() {
        // The widest case: the longer name with its check.
        show(downloadRules(*DownloadRuleType.entries.toTypedArray()))

        val segments = rule.onAllNodes(radio)
        repeat(10) { index ->
            segments[index].performScrollTo().assertIsDisplayed()
            assertTrue(segments[index].getUnclippedBoundsInRoot().height >= TOUCH_TARGET)
            assertWhole(layoutOf(segments[index]))
        }
        // The two of a group are as high as each other.
        val heights = List(2) { segments[it].getUnclippedBoundsInRoot().height.value }
        assertEquals(heights[0], heights[1], 1f)
        rule.onNodeWithText(stringRes(NOTICE)).performScrollTo().assertIsDisplayed()
        become(downloadRules().copy(failedSaves = 1u))
        rule.onNodeWithText(stringRes(NOT_SAVED)).assertIsDisplayed()
    }

    /**
     * Every line fits in the text as it is drawn. `hasVisualOverflow` cannot say so: a centred text
     * narrower than its room counts as too wide.
     */
    private fun assertWhole(layout: TextLayoutResult) {
        val widest = (0 until layout.lineCount).maxOf { layout.getLineRight(it) - layout.getLineLeft(it) }
        assertTrue("$widest in ${layout.size}", widest <= layout.size.width + 1f)
        assertFalse(layout.didOverflowHeight)
    }

    private fun layoutOf(node: SemanticsNodeInteraction): TextLayoutResult {
        val results = mutableListOf<TextLayoutResult>()
        node.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(results) }
        return results.single()
    }

    @Test
    fun `the ViewModel closes its object`() {
        val viewModel = DownloadRulesViewModel(core, screenInputsOf(DownloadRulesRoute))
        assertClosesItsHandles(viewModel, screen.script)
    }

    private companion object {
        const val SNACKBAR_MILLIS = 6_000L
        val TOUCH_TARGET: Dp = 48.dp
    }
}
