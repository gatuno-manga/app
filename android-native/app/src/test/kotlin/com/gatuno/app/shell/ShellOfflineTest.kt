package com.gatuno.app.shell

import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.StartDestination
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val BANNER = "Offline: showing saved data"

/** The offline banner (`HOME-O5`, `HOME-A6`) and the error screens (`HOME-C18`, `HOME-R6`, `HOME-G6`). */
@RunWith(RobolectricTestRunner::class)
internal class ShellOfflineTest : ShellTest() {
    private fun show(width: Dp = ShellFixture.COMPACT) {
        compose.setContent { fixture.Shell(width) }
        compose.waitForIdle()
    }

    private val banner get() = compose.onNodeWithText(BANNER)

    @Test
    fun the_banner_shows_while_the_app_crate_says_offline_and_hides_when_it_says_online() {
        show()
        banner.assertDoesNotExist()

        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        banner.assertIsDisplayed()

        tellGlobal(GLOBAL)
        compose.mainClock.advanceTimeBy(1_000)
        banner.assertDoesNotExist()
    }

    @Test
    fun the_banner_follows_a_change_told_while_a_screen_outside_the_tabs_covers_them() {
        show()
        open("Home", Destination.SignIn(null))
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        back()
        banner.assertIsDisplayed()

        open("Home", Destination.SignIn(null))
        tellGlobal(GLOBAL)
        back()
        compose.mainClock.advanceTimeBy(1_000)
        banner.assertDoesNotExist()
    }

    @Test
    fun `no banner shows over a page that says nothing is saved`() {
        assertSilencedByThePage(ShellFixture.COMPACT)
    }

    @Test
    fun `no banner shows over a page that says nothing is saved beside the rail`() {
        assertSilencedByThePage(ShellFixture.WIDE)
    }

    /** The home says nothing is saved, and the library, another tab, does not. */
    private fun assertSilencedByThePage(width: Dp) {
        show(width)
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        banner.assertIsDisplayed()

        compose.runOnUiThread { fixture.screens.nothingSaved += "Home" }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(1_000)
        banner.assertDoesNotExist()

        // The home stays composed in its hidden tab, and says nothing there.
        tab("Library").performClick()
        compose.waitForIdle()
        banner.assertIsDisplayed()

        tab("Home").performClick()
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(1_000)
        banner.assertDoesNotExist()
    }

    @Test
    fun `a page with its own words has them in the banner, and no other page does`() {
        assertWordsOfThePage(ShellFixture.COMPACT)
    }

    @Test
    fun `a page with its own words has them in the banner beside the rail`() {
        assertWordsOfThePage(ShellFixture.WIDE)
    }

    private fun assertWordsOfThePage(width: Dp) {
        fixture.screens.bannerWords["Library"] = DesignR.string.offline_empty_title
        val own = stringRes(DesignR.string.offline_empty_title)
        show(width)
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        banner.assertIsDisplayed()

        tab("Library").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(own).assertIsDisplayed()
        banner.assertDoesNotExist()

        // The library stays composed in its hidden tab.
        tab("Home").performClick()
        compose.waitForIdle()
        banner.assertIsDisplayed()
        compose.onNodeWithText(own).assertDoesNotExist()
    }

    @Test
    fun the_banner_is_a_polite_live_region() {
        show()
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))

        banner.assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
    }

    @Test
    fun the_banner_is_out_of_semantics_while_it_collapses() {
        show()
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        compose.mainClock.autoAdvance = false

        compose.runOnUiThread { app.tellGlobal(GLOBAL) }
        compose.mainClock.advanceTimeByFrame()
        compose.mainClock.advanceTimeByFrame()

        banner.assertDoesNotExist()
        compose.mainClock.autoAdvance = true
    }

    @Test
    fun the_banner_sits_above_the_bottom_bar() {
        show(ShellFixture.COMPACT)
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))

        val bar = tab("Home").getBoundsInRoot()
        val strip = banner.getBoundsInRoot()
        assertTrue(strip.bottom <= bar.top + 1.dp)
    }

    @Test
    fun with_the_rail_the_banner_sits_above_the_content_and_beside_the_rail() {
        show(ShellFixture.WIDE)
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))

        val rail = tab("Home").getBoundsInRoot()
        val strip = banner.getBoundsInRoot()
        val content = compose.onNodeWithText("screen Home").getBoundsInRoot()
        assertTrue(strip.left >= rail.right - 1.dp)
        assertTrue(strip.bottom <= content.top + 1.dp)
    }

    @Test
    fun the_banner_follows_only_the_global_state_and_not_the_navigation_state() {
        show()
        tell(NAV)
        banner.assertDoesNotExist()
        tellGlobal(GLOBAL.copy(connection = Connection.OFFLINE))
        tell(NAV)
        banner.assertIsDisplayed()
    }

    @Test
    fun the_error_destination_shows_the_error_screen_with_a_labelled_arrow_and_a_home_button() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        app.answerOpen = { Destination.Failure }
        open("BookDetails 0", Destination.Library)

        assertPageNotFound(
            "Page not found",
            "We could not find that page",
            "The address you opened does not exist or was moved.",
        )
        compose.onNodeWithContentDescription("Back").assertIsDisplayed()

        compose.onNodeWithContentDescription("Back").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("We could not find that page").assertDoesNotExist()
        screen("BookDetails 0").assertIsDisplayed()
    }

    private fun assertPageNotFound(
        bar: String,
        heading: String,
        message: String,
    ) {
        compose.onNodeWithText(bar).assertIsDisplayed()
        compose.onNodeWithText(heading).assertIsDisplayed().assert(isHeading())
        compose.onNodeWithText(message).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the screen that cannot be shown has the words of the frame in Portuguese`() {
        show()
        app.answerOpen = { if (it == Destination.Library) Destination.Failure else it }
        open("Home", Destination.Library)

        assertPageNotFound(
            "Página não encontrada",
            "Não encontramos essa página",
            "O endereço que você abriu não existe ou foi movido.",
        )
    }

    @Test
    fun the_home_button_of_the_error_screen_opens_home_through_the_app_crate() {
        show()
        app.answerOpen = { if (it == Destination.Library) Destination.Failure else it }
        open("Home", Destination.Library)
        app.opens.clear()

        compose.onNodeWithText("Go home").performClick()
        compose.waitForIdle()

        assertEquals(listOf<Destination>(Destination.Home), app.opens)
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun the_fatal_error_covers_the_stack_with_the_string_of_its_code_and_never_the_code() {
        show()

        tellGlobal(GLOBAL.copy(fatal = ErrorCode.Tls()))

        compose.onNodeWithText("The app cannot continue").assertIsDisplayed()
        compose.onNodeWithText("The server's certificate is not trusted.").assertIsDisplayed()
        compose.onNodeWithText("Tls", substring = true, ignoreCase = true).assertDoesNotExist()
        screen("Home").assertDoesNotExist()
        compose.onNodeWithContentDescription("Back").assertDoesNotExist()
        compose.onNodeWithText("Go home").assertDoesNotExist()
    }

    @Test
    fun back_on_the_fatal_error_screen_leaves_the_app() {
        show()
        tellGlobal(GLOBAL.copy(fatal = ErrorCode.Tls()))
        assertFalse(compose.activity.isFinishing)

        back()

        assertTrue(compose.activity.isFinishing)
    }

    @Test
    fun back_when_the_app_crate_cannot_name_the_fallback_leaves_the_app() {
        app.failPopFallback = true
        app.current = NAV.copy(start = StartDestination.WELCOME)
        show()
        compose.runOnUiThread {
            fixture.shell.stacks.root.navigate(ReaderRoute("123e4567-e89b-12d3-a456-426614174000")) {
                popUpTo<WelcomeRoute> { inclusive = true }
            }
        }
        compose.waitForIdle()

        back()

        assertTrue(compose.activity.isFinishing)
    }

    @Test
    @Config(qualifiers = "pt-w1000dp-h900dp")
    fun the_fatal_error_text_is_localized() {
        show()

        tellGlobal(GLOBAL.copy(fatal = ErrorCode.Tls()))

        compose.onNodeWithText("O app não pode continuar").assertIsDisplayed()
        compose.onNodeWithText("O certificado do servidor não é confiável.").assertIsDisplayed()
    }

    @Test
    fun back_on_an_only_screen_outside_the_tabs_shows_the_fallback_and_a_second_back_does_not_return() {
        // The stack of a start that never showed the tabs: the reader is its only entry.
        app.current = NAV.copy(start = StartDestination.WELCOME)
        show()
        compose.runOnUiThread {
            fixture.shell.stacks.root.navigate(ReaderRoute("123e4567-e89b-12d3-a456-426614174000")) {
                popUpTo<WelcomeRoute> { inclusive = true }
            }
        }
        compose.waitForIdle()
        screen("Reader").assertIsDisplayed()

        back()
        screen("Home").assertIsDisplayed()
        assertEquals(1, app.popFallbackReads)

        back()
        screen("Reader").assertDoesNotExist()
        assertEquals(1, app.popFallbackReads)
    }

    @Test
    fun back_with_something_under_pops_and_does_not_read_the_fallback() {
        show()
        open("Home", Destination.BookDetails(BOOK))

        back()

        screen("Home").assertIsDisplayed()
        assertEquals(0, app.popFallbackReads)
    }

    @Test
    fun back_at_a_tab_root_changes_nothing_and_reads_no_fallback() {
        show()
        back()
        screen("Home").assertIsDisplayed()
        assertEquals(0, app.popFallbackReads)
        assertTrue(compose.activity.isFinishing)
    }
}
