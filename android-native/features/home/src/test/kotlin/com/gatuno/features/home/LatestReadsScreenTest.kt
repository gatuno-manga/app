package com.gatuno.features.home

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LatestRead
import com.gatuno.core.ffi.LatestReadPlace
import com.gatuno.core.ffi.LatestReadsMore
import com.gatuno.core.ffi.LatestReadsPhase
import com.gatuno.core.ffi.LatestReadsState
import com.gatuno.core.ffi.LatestReadsViewer
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.ChapterId
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.LatestReadsRoute
import com.gatuno.features.home.latest.LatestReadsScreen
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeHomeObject
import com.gatuno.testing.fakes.FakeLatestReadsScreen
import com.gatuno.testing.fakes.ScriptedImages
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import java.time.LocalDate
import kotlin.coroutines.EmptyCoroutineContext
import com.gatuno.designsystem.R as DesignR

private val Today = LocalDate.now().toEpochDay()

private fun chapterId(number: Int) = ChapterId("10000000-0000-4000-8000-%012d".format(number))

/** Chapter [number] of book [number], read today on page 12. */
private fun read(number: Int) =
    LatestRead(
        bookId = bookId(number),
        chapterId = chapterId(number),
        title = "Book $number",
        cover = null,
        number = number.toDouble(),
        place = LatestReadPlace.Page(12u),
        readAtMillis = 0L,
        epochDay = Today,
        others = 0u,
    )

/** The history of a signed-in user that shows [reads] and ends there. */
private fun history(vararg reads: LatestRead) =
    LatestReadsState(LatestReadsViewer.ACCOUNT, LatestReadsPhase.SHOWN, reads.toList(), LatestReadsMore.END)

private fun nothing(phase: LatestReadsPhase) = history().copy(phase = phase)

@RunWith(AndroidJUnit4::class)
class LatestReadsScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val opened = mutableListOf<Destination>()
    private var backs = 0
    private val lifecycle = DrivenLifecycle()

    private val navigator =
        object : Navigator {
            override fun open(destination: Destination) {
                opened += destination
            }

            override fun signedIn(returnTo: ReturnTarget?) = Unit

            override fun back() {
                backs++
            }
        }

    private fun show(
        first: LatestReadsState,
        clock: (() -> Long)? = null,
    ): FakeLatestReadsScreen {
        val history = FakeLatestReadsScreen(first)
        val home = FakeHomeObject(ready()).also { it.history = history }
        val core =
            FakeCore().also {
                it.home = home
                it.images = ScriptedImages()
            }
        val page = pageOf(clock)
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ImagePathsProvider(imagePathsOf(core), EmptyCoroutineContext) {
                    NavHost(rememberNavController(), startDestination = LatestReadsRoute) {
                        composable<LatestReadsRoute> {
                            CompositionLocalProvider(LocalLifecycleOwner provides lifecycle) {
                                page(ScreenContext(core, navigator = navigator))
                            }
                        }
                    }
                }
            }
        }
        rule.waitForIdle()
        return history
    }

    /** The page the feature answers, or one that takes the day from [clock]. */
    private fun pageOf(clock: (() -> Long)?): FeatureScreen {
        val entry = checkNotNull(HomeFeature().screen(Destination.LatestReads))
        return clock?.let { day -> { context -> LatestReadsScreen(context, day) } } ?: entry
    }

    private fun commands(history: FakeLatestReadsScreen) = history.script.commands.map { it.name }

    private fun scrollTo(matcher: SemanticsMatcher) = rule.onNode(hasScrollToNodeAction()).performScrollToNode(matcher)

    @Test
    fun `the entries are under the day they were read and say the chapter, the place and the others`() {
        show(
            history(
                read(1).copy(others = 2u),
                read(2).copy(place = LatestReadPlace.Completed),
                read(3).copy(epochDay = Today - 1, number = 10.5),
                read(4).copy(epochDay = LocalDate.of(2026, 10, 25).toEpochDay(), number = null),
            ),
        )

        rule.onNodeWithText("Today").assertIsDisplayed()
        rule.onNodeWithText("Chapter 1 · Page 12").assertIsDisplayed()
        rule.onNodeWithText("2 more chapters on this day", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Chapter 2 · Completed").assertIsDisplayed()
        scrollTo(hasText("Yesterday"))
        scrollTo(hasText("Chapter 10.5 · Page 12"))
        scrollTo(hasText("October 25, 2026"))
        scrollTo(hasText("Book 4"))
        rule.onNodeWithText("Page 12").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "+pt-rBR")
    fun `in Portuguese the day, the chapter and the others are written so`() {
        show(history(read(1).copy(others = 1u, epochDay = LocalDate.of(2026, 10, 25).toEpochDay())))

        rule.onNodeWithText("25 de outubro de 2026").assertIsDisplayed()
        rule.onNodeWithText("Capítulo 1 · Página 12").assertIsDisplayed()
        rule.onNodeWithText("mais 1 capítulo neste dia", substring = true).assertIsDisplayed()
    }

    @Test
    fun `a row opens its chapter where it was left and its button opens the book`() {
        show(history(read(1)))

        rule.onNodeWithText("Book 1").performClick()
        rule.onNodeWithContentDescription("Open the book, Book 1").performClick()

        assertEquals(
            listOf(Destination.Reader(chapterId(1), null), Destination.BookDetails(bookId(1))),
            opened,
        )
    }

    @Test
    fun `a book that is not saved says so, has no button and still opens its chapter`() {
        show(history(read(1).copy(title = null, number = null)))

        rule.onNodeWithText("Book not saved on this device yet").performClick()

        rule.onNodeWithText("Loads when the server answers").assertIsDisplayed()
        rule.onAllNodes(hasContentDescription("Open the book", substring = true)).assertCountEquals(0)
        assertEquals(listOf<Destination>(Destination.Reader(chapterId(1), null)), opened)
    }

    @Test
    fun `a guest is told the history is of this device and can sign in`() {
        show(history(read(1)).copy(viewer = LatestReadsViewer.GUEST))

        rule.onNodeWithText("As a guest, this history stays on this device only.").assertIsDisplayed()
        rule.onNodeWithText("Sign in").performClick()

        assertEquals(listOf<Destination>(Destination.SignIn(null)), opened)
    }

    @Test
    fun `a signed-in user has no guest note`() {
        show(history(read(1)))

        rule.onNodeWithText("Sign in").assertDoesNotExist()
    }

    @Test
    fun `an empty history offers the books`() {
        show(nothing(LatestReadsPhase.EMPTY))

        rule.onNodeWithText("Your reading history is empty.").assertIsDisplayed()
        rule.onNodeWithText("Explore books").performClick()

        assertEquals(listOf<Destination>(Destination.Browse(LaunchIntent(null, null))), opened)
    }

    @Test
    fun `a history that cannot be read offers a retry`() {
        val history = show(nothing(LatestReadsPhase.FAILED))

        rule.onNodeWithText("Could not load the history.").assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        rule.waitForIdle()

        assertEquals(1, commands(history).count { it == "retry" })
    }

    @Test
    fun `the first read is one loading item`() {
        show(nothing(LatestReadsPhase.LOADING))

        rule.onAllNodes(hasContentDescription(text(DesignR.string.common_loading))).assertCountEquals(1)
    }

    @Test
    fun `the days are headings and the bar goes back`() {
        show(history(read(1)))

        rule.onNodeWithText("Today").assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading))
        rule.onNodeWithContentDescription(text(DesignR.string.page_back)).performClick()

        assertEquals(1, backs)
    }

    @Test
    fun `the older days are asked for near the end only`() {
        val reads = Array(30) { read(it + 1) }
        val history = show(history(*reads).copy(more = LatestReadsMore.OLDER))
        assertEquals(0, commands(history).count { it == "older" })

        scrollTo(hasText("Book 30"))
        rule.waitForIdle()

        assertEquals(1, commands(history).count { it == "older" })
    }

    @Test
    fun `older days that could not be read offer a retry at the end`() {
        val history = show(history(read(1)).copy(more = LatestReadsMore.FAILED))

        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        rule.waitForIdle()

        assertEquals(1, commands(history).count { it == "retry" })
        assertEquals(0, commands(history).count { it == "older" })
    }

    @Test
    fun `a page that comes back after midnight says yesterday of what it said today`() {
        var day = Today
        show(history(read(1))) { day }
        rule.onNodeWithText("Today").assertIsDisplayed()

        rule.runOnUiThread { lifecycle.move(Lifecycle.State.CREATED) }
        rule.waitForIdle()
        day = Today + 1
        rule.runOnUiThread { lifecycle.move(Lifecycle.State.RESUMED) }
        rule.waitForIdle()

        rule.onNodeWithText("Yesterday").assertIsDisplayed()
        rule.onNodeWithText("Today").assertDoesNotExist()
    }

    @Test
    fun `the object is told when the page leaves the display and comes back`() {
        val history = show(history(read(1)))
        assertEquals(listOf("shown"), commands(history))

        rule.runOnUiThread { lifecycle.move(Lifecycle.State.CREATED) }
        rule.waitForIdle()
        rule.runOnUiThread { lifecycle.move(Lifecycle.State.RESUMED) }
        rule.waitForIdle()

        assertEquals(listOf("shown", "hidden", "shown"), commands(history))
    }
}
