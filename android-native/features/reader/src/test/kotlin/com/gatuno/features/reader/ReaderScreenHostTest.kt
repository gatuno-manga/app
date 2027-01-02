package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTextRefusal
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.TextFormat
import com.gatuno.designsystem.components.atoms.PAGE_PICTURE_TAG
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.fakes.pictureFile
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The reader destination in a back stack of its own: Next pushes, Back returns (`READ-C12`). */
@RunWith(RobolectricTestRunner::class)
class ReaderScreenHostTest {
    @get:Rule
    val rule = createComposeRule()

    private val reader = TextReaderObject(ReaderState.Loaded(between()))
    private val core =
        FakeCore().apply {
            reader = this@ReaderScreenHostTest.reader
            preferences = FakeReaderPreferences()
        }
    private lateinit var controller: NavHostController

    /** What was opened, with the commands the first reader object had received by then. */
    private val opened = mutableListOf<Pair<Destination, List<String>>>()

    private val asked = mutableListOf<Destination>()

    private fun ReaderChapter.asText() = copy(body = textChapter(paragraphs(1)).body)

    private val navigator =
        object : Navigator {
            override fun open(destination: Destination) {
                if (destination is Destination.BookDetails) {
                    asked += destination
                    return
                }
                opened += destination to commandsOfTheFirst()
                controller.navigate(DestinationCodec.toRoute(destination))
            }

            override fun signedIn(returnTo: ReturnTarget?) = Unit

            override fun back() {
                controller.popBackStack()
            }
        }

    private fun commandsOfTheFirst() =
        reader.screens
            .first()
            .script.commands
            .map { it.name }

    /** The lifecycle the navigation host follows, which a test stops as the system would. */
    private val host =
        object : LifecycleOwner {
            override val lifecycle = LifecycleRegistry(this)
        }

    /** Shows the reader of [CHAPTER] over another page, so that Back has somewhere to go. */
    private fun show() {
        val screen = checkNotNull(ReaderFeature().screen(Destination.Reader(PREVIOUS, null)))
        rule.runOnUiThread { host.lifecycle.currentState = Lifecycle.State.RESUMED }
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                CompositionLocalProvider(LocalLifecycleOwner provides host) {
                    controller = rememberNavController()
                    NavHost(controller, HomeRoute) {
                        composable<HomeRoute> { Box(Modifier) }
                        composable<ReaderRoute> { screen(ScreenContext(core, navigator = navigator)) }
                    }
                }
            }
        }
        rule.waitForIdle()
        rule.runOnUiThread { controller.navigate(ReaderRoute(CHAPTER)) }
        rule.waitForIdle()
    }

    /** Taps Next with a save that does not end until the answer is completed. */
    private fun nextWithASlowSave(): CompletableDeferred<Unit> {
        val saving = CompletableDeferred<Unit>()
        reader.screens
            .single()
            .finishing = saving
        showBars()
        click(R.string.reader_reading_next_chapter)
        return saving
    }

    @get:Rule
    val folder = TemporaryFolder()

    /** The wiring of the feature: the slot, the ViewModel's pages and the reader object. */
    @Test
    fun an_image_chapter_shows_its_pages() {
        val page = pictureFile(folder.root)
        reader.onScreen = { screen -> screen.pageAnswer = { page.path } }

        show()

        // The size of a file is read off the main thread.
        rule.waitUntil(TIMEOUT) {
            rule.onAllNodes(hasTestTag(PAGE_PICTURE_TAG), useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()
        }
        assertTrue(
            reader.screens
                .single()
                .pageRequests
                .contains(11u),
        )
    }

    @Test
    fun back_during_the_save_of_next_opens_nothing() {
        show()
        val saving = nextWithASlowSave()
        rule.mainClock.autoAdvance = false

        // The save ends while the reader is still composed, on its way out.
        rule.runOnUiThread { controller.popBackStack() }
        rule.mainClock.advanceTimeBy(SOME_FRAMES)
        rule.runOnUiThread { saving.complete(Unit) }
        rule.mainClock.advanceTimeBy(SOME_FRAMES)
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertEquals(emptyList<Pair<Destination, List<String>>>(), opened)
    }

    @Test
    fun a_save_that_ends_in_the_background_opens_the_chapter_on_the_way_back() {
        show()
        val saving = nextWithASlowSave()

        rule.runOnUiThread { host.lifecycle.currentState = Lifecycle.State.CREATED }
        rule.waitForIdle()
        rule.runOnUiThread { saving.complete(Unit) }
        rule.waitForIdle()
        assertEquals(emptyList<Pair<Destination, List<String>>>(), opened)
        rule.runOnUiThread { host.lifecycle.currentState = Lifecycle.State.RESUMED }
        rule.waitForIdle()

        assertEquals(listOf<Destination>(Destination.Reader(NEXT, null)), opened.map { it.first })
    }

    @Test
    fun next_of_the_panel_marks_first_and_opens_one_chapter_on_a_double_tap() {
        reader.first = ReaderState.Loaded(between(ReaderContentType.TEXT, pages = 1, startPage = 0).asText())
        show()
        val saving = CompletableDeferred<Unit>()
        reader.screens
            .single()
            .finishing = saving
        val next = rule.onNodeWithText(stringRes(R.string.reader_end_next))

        next.performClick()
        next.performClick()
        rule.waitForIdle()
        assertEquals(emptyList<Pair<Destination, List<String>>>(), opened)
        rule.runOnUiThread { saving.complete(Unit) }
        rule.waitForIdle()

        assertEquals(listOf<Destination>(Destination.Reader(NEXT, null)), opened.map { it.first })
        assertEquals(1, opened.single().second.count { it == "markFinished" })
    }

    @Test
    fun back_to_the_book_of_the_panel_asks_for_the_page_of_the_book() {
        val chapter = between(ReaderContentType.TEXT, pages = 1, startPage = 0).asText()
        reader.first = ReaderState.Loaded(chapter)
        show()

        rule.onNodeWithText(stringRes(R.string.reader_end_back)).performClick()
        rule.waitForIdle()

        assertEquals(listOf<Destination>(Destination.BookDetails(chapter.bookId)), asked)
    }

    @Test
    fun the_settings_button_of_a_text_chapter_opens_the_sheet() {
        reader.first = ReaderState.Loaded(textChapter(paragraphs(3)))
        show()
        showBars()

        click(R.string.reader_reading_settings_action)

        rule.onNodeWithText(stringRes(R.string.reader_reading_settings_title)).assertIsDisplayed()
    }

    @Test
    fun a_text_chapter_is_drawn_by_the_screen_of_the_app() {
        reader.first = ReaderState.Loaded(textChapter(paragraphs(3)))

        show()

        rule.onNodeWithText("Paragraph 1.", substring = true).assertIsDisplayed()
    }

    @Test
    fun a_text_chapter_too_large_to_parse_says_so_in_the_app() {
        val refused = ReaderBody.TextRefused(TextFormat.PLAIN, ReaderTextRefusal.TOO_LARGE)
        reader.first = ReaderState.Loaded(chapter(ReaderContentType.TEXT, refused))

        show()

        rule.onNodeWithText(stringRes(R.string.reader_load_text_too_large)).assertIsDisplayed()
    }

    @Test
    fun back_during_a_scroll_tells_what_it_came_to_before_the_object_ends() {
        reader.first = ReaderState.Loaded(textChapter(paragraphs(60)))
        show()
        val screen = reader.screens.single()
        val reported = screen.reports.size
        rule.mainClock.autoAdvance = false
        val list = rule.onNodeWithTag(TEXT_TAG)
        list.performTouchInput { down(center) }
        repeat(10) {
            list.performTouchInput { moveBy(Offset(0f, -300f), 16) }
            rule.mainClock.advanceTimeBy(16)
        }

        rule.runOnUiThread { controller.popBackStack() }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertTrue(screen.reports.size > reported)
        assertTrue(
            screen.reports
                .last()
                .first.block > 5u,
        )
        val names = screen.script.commands.map { it.name }
        assertTrue("$names", names.lastIndexOf("textVisible") < names.indexOf("finish"))
        assertEquals(1, screen.script.closeCount)
    }

    private fun showBars() {
        val show = stringRes(R.string.reader_reading_show_controls)
        rule
            .onNode(SemanticsMatcher(show) { it.config.getOrNull(SemanticsActions.OnClick)?.label == show })
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()
    }

    private fun click(description: Int) {
        rule.onNodeWithContentDescription(stringRes(description)).performClick()
        rule.waitForIdle()
    }

    @Test
    fun next_pushes_the_chapter_after_marking_and_back_returns_to_the_one_left() {
        show()
        showBars()

        click(R.string.reader_reading_next_chapter)

        assertEquals(listOf(Destination.Reader(NEXT, null) to listOf("pageVisible", "markFinished", "leave")), opened)
        assertEquals(listOf(null, null), reader.opened.map { it.page })
        assertEquals(NEXT, reader.opened.last().chapterId)
        rule.runOnUiThread { controller.popBackStack() }
        rule.waitForIdle()

        // The same object, not closed, with its bars as left; and it can be left again.
        assertEquals(2, reader.screens.size)
        assertEquals(
            0,
            reader.screens
                .first()
                .script.closeCount,
        )
        rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_next_chapter)).assertIsDisplayed()
        click(R.string.reader_reading_previous_chapter)
        assertEquals(Destination.Reader(PREVIOUS, null), opened.last().first)
    }

    private companion object {
        /** Part of the transition of the navigation host, which takes longer. */
        const val SOME_FRAMES = 100L
        const val TIMEOUT = 10_000L
    }
}
