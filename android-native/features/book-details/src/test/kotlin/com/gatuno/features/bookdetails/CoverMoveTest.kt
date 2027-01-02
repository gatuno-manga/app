package com.gatuno.features.bookdetails

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.book.CoverSpot
import com.gatuno.designsystem.book.CoverTransitionLayout
import com.gatuno.designsystem.book.CoverTransitionPage
import com.gatuno.designsystem.book.CoverTransitions
import com.gatuno.designsystem.book.LocalCoverTransitions
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.imagePathsOf
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.HeroColors
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.featureapi.window.SystemBarBackgrounds
import com.gatuno.testing.fakes.pictureFile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.coroutines.EmptyCoroutineContext

private const val CARDS = "cards"

/** What a cover draws before its picture, and without one: the only trace of a cover in semantics. */
private val isTile = hasTestTag("image-plain") or hasTestTag("image-error")

/** The cover of the details: where it comes from, and what is drawn over it (`BOOK-C12`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class CoverMoveTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    @get:Rule
    val folder = TemporaryFolder()

    /** Not the cover the details answer, so a request for it can only come from the card. */
    private val tapped = ImageResource.Cover(BOOK, "https://example.com/covers/small.png")
    private lateinit var controller: NavHostController
    private var transitions: CoverTransitions? = null
    private val spot = CoverSpot(BOOK, "row")

    /** A card in the top corner, 60 dp wide, and the details over it, in a host as the shell has. */
    @Composable
    private fun Host(fixture: BookDetailsFixture) {
        controller = rememberNavController()
        val screen = checkNotNull(BookDetailsFeature().screen(Destination.BookDetails(BOOK)))
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(imagePathsOf(fixture.core), EmptyCoroutineContext) {
                CoverTransitionLayout {
                    NavHost(controller, startDestination = CARDS) {
                        composable(CARDS) { entry ->
                            CoverTransitionPage(entry.id, this) {
                                transitions = LocalCoverTransitions.current
                                Box(Modifier.cardCover(spot).size(60.dp, 90.dp))
                            }
                        }
                        composable<BookDetailsRoute> { entry ->
                            CoverTransitionPage(entry.id, this) {
                                screen(ScreenContext(fixture.core, navigator = fixture.navigator))
                            }
                        }
                    }
                }
            }
        }
    }

    private fun tap() =
        rule.runOnUiThread {
            transitions?.tapped(spot, tapped)
            controller.navigate(BookDetailsRoute(BOOK.value))
        }

    @Test
    fun `while the book loads the page has the cover of the card, behind the header too`() {
        val fixture = BookDetailsFixture(BookDetailsState.Loading)
        rule.setContent { Host(fixture) }
        tap()
        rule.waitForIdle()

        assertEquals(listOf(tapped, tapped), fixture.images.asked)
    }

    private fun tiles() = rule.onAllNodes(isTile, useUnmergedTree = true)

    @Test
    fun `the cover of the header comes from the card`() {
        rule.setContent { Host(BookDetailsFixture(BookDetailsState.Loading)) }
        rule.waitForIdle()
        rule.mainClock.autoAdvance = false
        tap()
        rule.waitUntil {
            rule.mainClock.advanceTimeByFrame()
            tiles().fetchSemanticsNodes().isNotEmpty()
        }

        val start = tiles()[0].getBoundsInRoot()
        assertTrue("$start is near the card", start.width < 130.dp && start.left < 60.dp)
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
        assertEquals(
            200f,
            tiles()[0]
                .getBoundsInRoot()
                .width.value,
            1f,
        )
    }

    private val behindStatusBar get() = SystemBarBackgrounds.of(rule.activity.window)

    @Test
    fun `a cover that is there takes the status bar, until the header is gone`() {
        val fixture = BookDetailsFixture(loaded(details((1..60).map { chapter(it) })))
        val cover = ImageResource.Cover(BOOK, checkNotNull(Book.cover))
        val file = pictureFile(folder.root)
        fixture.images.answer(cover) { file.path }
        fixture.show(rule)
        rule.waitUntil { behindStatusBar != null }
        assertEquals(HeroColors.scrim, behindStatusBar)
        assertNull(SystemBarBackgrounds.ofNavigation(rule.activity.window))

        rule.onNode(hasScrollToNodeAction()).performScrollToIndex(5)
        rule.waitForIdle()

        assertNull(behindStatusBar)
    }

    @Test
    fun `a cover that failed leaves the status bar to the theme`() {
        BookDetailsFixture().show(rule)

        assertNull(behindStatusBar)
    }
}
