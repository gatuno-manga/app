package com.gatuno.app.shell

import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.ids.ChapterId
import com.gatuno.designsystem.theme.ReaderPalettes
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val READER = "Reader"
private val CHAPTER = Destination.Reader(ChapterId("123e4567-e89b-12d3-a456-426614174000"), 0u)

private enum class BarIcons { Light, Dark }

/**
 * The icons of the system bars follow the background of a reader while it is on screen, and the app
 * theme the rest of the time (`DESIGN.md`, "Status bar icon brightness"; #847).
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1400dp-h900dp")
internal class ShellSystemBarsTest : ShellTest() {
    private var choice by mutableStateOf(ThemeChoice.Light)

    private fun show(width: Dp = ShellFixture.COMPACT) {
        compose.runOnUiThread {
            compose.activity.setContent { AppThemeHost(choice) { fixture.Shell(width) } }
        }
        compose.waitForIdle()
    }

    /** The app theme is Light and the reader is dark, unless a test says otherwise. */
    private fun showReader(width: Dp = ShellFixture.COMPACT) {
        fixture.screens.barBackgrounds[READER] = ReaderPalettes.AltoContraste.background
        show(width)
        assertIcons(BarIcons.Dark)
        open("Home", CHAPTER)
        screen(READER).assertIsDisplayed()
    }

    /** Android names the bar: a light one has dark icons. */
    private val iconsOf = { lightBar: Boolean -> if (lightBar) BarIcons.Dark else BarIcons.Light }

    private fun assertIcons(expected: BarIcons) = assertIcons(expected, expected)

    private fun assertIcons(
        status: BarIcons,
        navigation: BarIcons,
    ) {
        val window = compose.activity.window
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        assertEquals("status bar", status, iconsOf(bars.isAppearanceLightStatusBars))
        assertEquals("navigation bar", navigation, iconsOf(bars.isAppearanceLightNavigationBars))
    }

    @Test
    fun a_dark_reader_in_the_light_theme_has_light_icons_until_it_is_left() {
        showReader()
        assertIcons(BarIcons.Light)

        back()
        screen("Home").assertIsDisplayed()
        assertIcons(BarIcons.Dark)
    }

    @Test
    fun a_change_of_the_reader_theme_or_of_the_app_theme_while_reading_keeps_the_rule() {
        showReader()
        choice = ThemeChoice.Dark
        compose.waitForIdle()
        assertIcons(BarIcons.Light)

        fixture.screens.barBackgrounds[READER] = ReaderPalettes.Sepia.background
        compose.waitForIdle()
        assertIcons(BarIcons.Dark)

        back()
        assertIcons(BarIcons.Light)
    }

    @Test
    fun the_icons_change_as_the_transition_starts_in_both_directions() {
        showReader()
        back()
        compose.mainClock.autoAdvance = false

        open("Home", CHAPTER)
        repeat(A_FEW_FRAMES) { compose.mainClock.advanceTimeByFrame() }
        // Both screens are still drawn: the transition has not ended.
        screen("Home").assertExists()
        screen(READER).assertExists()
        assertIcons(BarIcons.Light)

        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        screen("Home").assertDoesNotExist()
        compose.mainClock.autoAdvance = false

        back()
        repeat(A_FEW_FRAMES) { compose.mainClock.advanceTimeByFrame() }
        screen(READER).assertExists()
        assertIcons(BarIcons.Dark)
    }

    @Test
    fun a_reader_under_the_lock_cover_does_not_decide() {
        showReader()

        tell(NAV.copy(cover = Cover.LOCKED))
        assertIcons(BarIcons.Dark)

        tell(NAV)
        screen(READER).assertIsDisplayed()
        assertIcons(BarIcons.Light)
    }

    @Test
    fun the_picture_of_a_book_page_under_the_lock_cover_does_not_decide() {
        fixture.screens.pictures += "BookDetails 0"
        show()
        open("Home", Destination.BookDetails(BOOK))
        assertIcons(status = BarIcons.Light, navigation = BarIcons.Dark)

        tell(NAV.copy(cover = Cover.LOCKED))
        assertIcons(BarIcons.Dark)

        tell(NAV)
        assertIcons(status = BarIcons.Light, navigation = BarIcons.Dark)
    }

    @Test
    fun a_change_of_server_takes_the_reader_and_its_icons_away() {
        showReader()

        tell(NAV.copy(serverChange = ServerChange.CHANGING))

        assertIcons(BarIcons.Dark)
    }

    /** The reader lives outside the tabs today; a screen inside one that asks must follow the same rule. */
    @Test
    fun a_screen_of_a_tab_that_is_not_shown_does_not_decide() {
        fixture.screens.barBackgrounds["BookDetails 0"] = ReaderPalettes.AltoContraste.background
        show()
        open("Home", Destination.BookDetails(BOOK))
        assertIcons(BarIcons.Light)

        tapTab("Library")
        assertIcons(BarIcons.Dark)

        tapTab("Home")
        assertIcons(BarIcons.Light)
    }

    @Test
    fun the_window_of_a_recreated_activity_follows_the_reader() {
        showReader()
        val before = compose.activity

        compose.activityRule.scenario.recreate()
        assertTrue(before !== compose.activity)
        show(ShellFixture.WIDE)

        screen(READER).assertIsDisplayed()
        assertIcons(BarIcons.Light)
        back()
        assertIcons(BarIcons.Dark)
    }

    @Test
    fun the_reader_covers_the_panes_from_840dp_and_decides_for_the_whole_window() {
        fixture.screens.barBackgrounds[READER] = ReaderPalettes.AltoContraste.background
        show(EXPANDED)
        open("Home", Destination.SettingsHub)
        compose.onNodeWithTag(LIST_PANE_TAG).assertExists()
        assertIcons(BarIcons.Dark)

        open("SettingsHub", CHAPTER)
        compose.onNodeWithTag(LIST_PANE_TAG).assertDoesNotExist()
        assertIcons(BarIcons.Light)

        back()
        compose.onNodeWithTag(LIST_PANE_TAG).assertExists()
        assertIcons(BarIcons.Dark)
    }

    private companion object {
        const val A_FEW_FRAMES = 5
        val EXPANDED = 900.dp
    }
}
