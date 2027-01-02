package com.gatuno.features.reader

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeReaderObject
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The reader destination in a back stack of its own: Next pushes, Back returns (`READ-C12`). */
@RunWith(RobolectricTestRunner::class)
class ReaderScreenHostTest {
    @get:Rule
    val rule = createComposeRule()

    private val reader = FakeReaderObject(ReaderState.Loaded(between()))
    private val core =
        FakeCore().apply {
            reader = this@ReaderScreenHostTest.reader
            preferences = FakeReaderPreferences()
        }
    private lateinit var controller: NavHostController

    /** What was opened, with the commands the first reader object had received by then. */
    private val opened = mutableListOf<Pair<Destination, List<String>>>()

    private val navigator =
        object : Navigator {
            override fun open(destination: Destination) {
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

    private fun show() {
        val screen = checkNotNull(ReaderFeature().screen(Destination.Reader(PREVIOUS, null)))
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                controller = rememberNavController()
                NavHost(controller, ReaderRoute(CHAPTER)) {
                    composable<ReaderRoute> { screen(ScreenContext(core, navigator = navigator)) }
                }
            }
        }
        rule.waitForIdle()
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

        assertEquals(listOf(Destination.Reader(NEXT, null) to listOf("markFinished")), opened)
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
}
