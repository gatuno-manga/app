package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val START = 5

/** "Picking up where you left off" and "Go to the start", over the screen of the app (#1020). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w400dp-h800dp")
class ResumeNoticeTest {
    @get:Rule
    val rule = createComposeRule()

    private val reader = TextReaderObject(ReaderState.Loaded(image()))
    private val core =
        FakeCore().apply {
            reader = this@ResumeNoticeTest.reader
            preferences = FakeReaderPreferences()
        }
    private lateinit var controller: NavHostController
    private val restoration by lazy { StateRestorationTester(rule) }

    private val navigator =
        object : Navigator {
            override fun open(destination: Destination) = controller.navigate(DestinationCodec.toRoute(destination))

            override fun signedIn(returnTo: ReturnTarget?) = Unit

            override fun back() {
                controller.popBackStack()
            }
        }

    private fun image(
        startPage: Int = START,
        width: Int = 400,
        height: Int = 600,
    ) = between(startPage = startPage).copy(
        pages = List(19) { ReaderPage(it.toUInt(), width.toUInt(), height.toUInt(), null) },
    )

    private fun text(start: ReaderPlace) = textChapter(paragraphs(40), start)

    private fun show(route: ReaderRoute = ReaderRoute(CHAPTER)) {
        val screen = checkNotNull(ReaderFeature().screen(Destination.Reader(PREVIOUS, null)))
        restoration.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                controller = rememberNavController()
                NavHost(controller, HomeRoute) {
                    composable<HomeRoute> { Box(Modifier) }
                    composable<ReaderRoute> { screen(ScreenContext(core, navigator = navigator)) }
                }
            }
        }
        rule.waitForIdle()
        rule.runOnUiThread { controller.navigate(route) }
        rule.waitForIdle()
    }

    private val message get() = stringRes(R.string.reader_reading_resumed)
    private val action get() = stringRes(R.string.reader_reading_go_to_start)

    private fun messages() = rule.onAllNodesWithText(message)

    private fun commands(name: String) =
        reader.screens
            .last()
            .script.commands
            .filter { it.name == name }

    private fun goToStart() {
        rule.onNodeWithText(action).performClick()
        rule.waitForIdle()
    }

    private fun showBars() {
        val show = stringRes(R.string.reader_reading_show_controls)
        rule
            .onNode(SemanticsMatcher(show) { it.config.getOrNull(SemanticsActions.OnClick)?.label == show })
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()
    }

    @Test
    fun a_chapter_left_in_the_middle_says_so_once_and_its_action_can_be_reached() {
        show()

        messages().assertCountEquals(1)
        rule.onNodeWithText(message).assertIsDisplayed()
        // One polite live region: a screen reader says it once, when it comes.
        val polite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        rule.onAllNodes(hasText(message) and hasAnyAncestor(polite)).assertCountEquals(1)
        rule.onNodeWithText(action).assertHasClickAction()
    }

    @Test
    fun the_message_leaves_by_itself_and_moves_nothing() {
        show()
        rule.mainClock.advanceTimeBy(8_000)
        messages().assertCountEquals(1)

        rule.mainClock.advanceTimeBy(4_000)

        messages().assertCountEquals(0)
        assertEquals(listOf(START.toUInt()), commands("pageVisible").map { it.arguments[0] })
    }

    @Test
    fun the_action_goes_to_the_first_page_and_that_is_what_is_saved() {
        show()

        goToStart()

        assertEquals(0u, commands("pageVisible").last().arguments[0])
        assertEquals(
            0f,
            rule
                .onAllNodesWithTag(pageTag(0), useUnmergedTree = true)[0]
                .getBoundsInRoot()
                .top.value,
            0f,
        )
        messages().assertCountEquals(0)
    }

    @Test
    fun the_start_is_saved_also_when_another_page_crosses_the_middle_there() {
        reader.first = ReaderState.Loaded(image(width = 400, height = 100))
        show()

        goToStart()

        assertEquals(0u, commands("pageVisible").last().arguments[0])
    }

    @Test
    fun the_action_takes_a_text_to_its_start_as_a_move() {
        reader.first = ReaderState.Loaded(text(ReaderPlace(20u, 0u.toUShort())))
        show()
        val screen = reader.screens.last()
        messages().assertCountEquals(1)

        goToStart()

        assertEquals(
            ReaderPlace(0u, 0u.toUShort()),
            screen.reports
                .last()
                .first,
        )
        assertEquals(0u, commands("pageVisible").last().arguments[0])
        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
    }

    @Test
    fun a_chapter_that_opens_at_its_start_says_nothing() {
        reader.first = ReaderState.Loaded(image(startPage = 0))

        show()

        messages().assertCountEquals(0)
    }

    @Test
    fun a_text_that_opens_at_its_start_says_nothing() {
        reader.first = ReaderState.Loaded(text(ReaderPlace(0u, 0u.toUShort())))

        show()

        messages().assertCountEquals(0)
    }

    @Test
    fun a_destination_that_names_a_page_says_nothing() {
        show(ReaderRoute(CHAPTER, START.toLong()))

        messages().assertCountEquals(0)
    }

    @Test
    fun a_screen_built_again_says_nothing() {
        show()
        messages().assertCountEquals(1)

        restoration.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        messages().assertCountEquals(0)
    }

    @Test
    fun back_from_the_next_chapter_says_nothing() {
        show()
        showBars()
        rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_next_chapter)).performClick()
        rule.waitForIdle()
        // The next chapter opens where it was left, which is not its start here: it says so.
        messages().assertCountEquals(1)
        rule.mainClock.advanceTimeBy(12_000)

        rule.runOnUiThread { controller.popBackStack() }
        rule.waitForIdle()

        messages().assertCountEquals(0)
    }

    @Test
    fun it_is_over_the_bottom_bar_and_covers_no_button_of_it() {
        show()
        showBars()

        val notice = rule.onNodeWithText(action).getBoundsInRoot()
        val next =
            rule
                .onNodeWithContentDescription(stringRes(R.string.reader_reading_next_chapter))
                .getBoundsInRoot()
        val pill =
            rule
                .onNodeWithText(
                    androidx.test.core.app.ApplicationProvider
                        .getApplicationContext<android.content.Context>()
                        .getString(R.string.reader_reading_page_progress, START + 1, 19, 32),
                ).getBoundsInRoot()

        assertTrue("$notice over $pill", notice.bottom <= pill.top)
        assertTrue("$notice over $next", notice.bottom <= next.top)
    }

    /** The place of another device is no reason to say it: #1020 leaves the move of #943 out. */
    @Test
    fun a_chapter_the_object_moves_from_its_start_says_nothing() {
        reader.first = ReaderState.Loaded(image(startPage = 0))
        show()

        rule.runOnUiThread {
            reader.screens
                .last()
                .script.state = ReaderState.Loaded(image(startPage = 9))
        }
        rule.waitForIdle()

        messages().assertCountEquals(0)
    }

    @Test
    fun a_move_of_the_object_does_not_say_it_a_second_time() {
        show()
        messages().assertCountEquals(1)
        rule.mainClock.advanceTimeBy(60_000)
        rule.waitForIdle()
        messages().assertCountEquals(0)

        rule.runOnUiThread {
            reader.screens
                .last()
                .script.state = ReaderState.Loaded(image(startPage = 9))
        }
        rule.waitForIdle()

        messages().assertCountEquals(0)
    }
}
