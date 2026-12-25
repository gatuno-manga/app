package com.gatuno.features.home

import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.HomeSectionError
import com.gatuno.core.ffi.HomeStatus
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.featureapi.TabReselected
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val AVATAR = "https://example.com/avatars/1.png"
private const val PHONE = "w390dp-h844dp"

/** The home over the fake core: what each state draws, and where each action goes. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = PHONE)
class HomeScreenTest {
    @get:Rule
    val rule = createComposeRule()

    /** The page is the outer of the scrolls: the rows and the carousel are inside it. */
    private fun page() = rule.onAllNodes(hasScrollToNodeAction()).onFirst()

    private fun scrollTo(matcher: SemanticsMatcher) = page().performScrollToNode(matcher).let { rule.onNode(matcher) }

    private fun row(title: Int) = isHeading() and hasText(text(title))

    private fun card(number: Int) = hasContentDescription("Book $number, " + text(DesignR.string.book_type_manga))

    private fun absent(title: Int) {
        val inPage = hasAnyDescendant(row(title))
        assertTrue(runCatching { page().performScrollToNode(row(title) or inPage) }.isFailure)
    }

    // The top bar (HOME-C1)

    @Test
    fun `the top bar shows the logo as the heading and the name of the user in the profile action`() {
        HomeFixture().show(rule)

        rule.onNode(isHeading() and hasContentDescription(text(DesignR.string.common_logo_label))).assertIsDisplayed()
        rule
            .onNode(button(text(DesignR.string.common_profile_named, "Ana")))
            .assertIsDisplayed()
            .assertHasClickAction()
    }

    @Test
    fun `the profile action follows a sign-in, a new avatar and a sign-out`() {
        val fixture = HomeFixture(profile = ProfileSummary.Guest)
        fixture.show(rule)
        rule.onNode(button(text(DesignR.string.common_sign_in))).assertIsDisplayed()

        fixture.account.script.state = ProfileSummary.SignedIn("Ana", AVATAR)
        rule.waitForIdle()
        rule.onNode(button(text(DesignR.string.common_profile_named, "Ana"))).assertIsDisplayed()
        assertTrue(ImageResource.Url(AVATAR) in fixture.images.asked)

        fixture.account.script.state = ProfileSummary.Guest
        rule.waitForIdle()
        rule.onNode(button(text(DesignR.string.common_sign_in))).assertIsDisplayed()
    }

    @Test
    fun `the profile action opens the settings`() {
        val fixture = HomeFixture()
        fixture.show(rule)

        rule.onNode(button(text(DesignR.string.common_profile_named, "Ana"))).performClick()

        assertEquals(listOf<Destination>(Destination.SettingsHub), fixture.navigator.opened)
    }

    // The sections and where they go

    @Test
    fun `Read now opens the details of the book of the slide`() {
        val fixture = HomeFixture()
        fixture.show(rule)

        rule.onNodeWithText("About Book 1").assertIsDisplayed()
        rule.onNode(button(text(R.string.home_home_featured_read_now))).performClick()

        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(1))), fixture.navigator.opened)
    }

    @Test
    fun `a card of each row opens the details of its book`() {
        val fixture = HomeFixture()
        fixture.show(rule)

        listOf(31, 21, 11).forEach { number ->
            page().performScrollToNode(hasAnyDescendant(card(number)))
            rule.onNode(card(number)).performClick()
        }

        val expected = listOf(31, 21, 11).map { Destination.BookDetails(bookId(it)) }
        assertEquals(expected, fixture.navigator.opened)
    }

    @Test
    fun `View all opens the books list in the order of its section and is named after it`() {
        val fixture = HomeFixture()
        fixture.show(rule)

        listOf(R.string.home_home_latest_updates_title, R.string.home_home_recently_added_title).forEach {
            scrollTo(button(text(R.string.home_home_view_all_of, text(it)))).assertHasClickAction().performClick()
        }

        val expected =
            listOf(
                BrowseSort.UPDATED_NEWEST,
                BrowseSort.ADDED_NEWEST,
            ).map { Destination.Browse(LaunchIntent(null, it)) }
        assertEquals(expected, fixture.navigator.opened)
    }

    @Test
    fun `continue reading has no View all`() {
        HomeFixture().show(rule)

        scrollTo(row(R.string.home_home_continue_reading_title)).assertExists()
        val name = text(R.string.home_home_view_all_of, text(R.string.home_home_continue_reading_title))
        rule.onNode(button(name)).assertDoesNotExist()
    }

    @Test
    fun `a hidden section draws neither its heading nor its row`() {
        HomeFixture(ready().copy(continueReading = hidden())).show(rule)

        scrollTo(row(R.string.home_home_latest_updates_title)).assertExists()
        absent(R.string.home_home_continue_reading_title)
    }

    @Test
    fun `the first load shows the headings over one loading item per section`() {
        val state = ready().copy(loading(), loading(UPDATED), loading(ADDED), hidden(), HomeStatus.Loading)
        HomeFixture(state).show(rule)

        rule.onAllNodes(hasContentDescription(text(DesignR.string.common_loading))).onFirst().assertIsDisplayed()
        scrollTo(row(R.string.home_home_latest_updates_title)).assertExists()
        scrollTo(row(R.string.home_home_recently_added_title)).assertExists()
        rule.onNodeWithText(text(R.string.home_home_featured_read_now)).assertDoesNotExist()
    }

    @Test
    fun `a failed refresh keeps the books and offers a retry in a live region`() {
        val state = ready().copy(latestUpdates = shown(book(21), sort = UPDATED, error = HomeSectionError.Offline))
        val fixture = HomeFixture(state)
        fixture.show(rule)

        page().performScrollToNode(hasAnyDescendant(card(21)))
        rule.onNode(card(21)).assertExists()
        rule
            .onNode(
                SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite) and
                    hasAnyDescendant(hasText(text(R.string.home_home_refresh_failed))),
            ).assertExists()
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        rule.waitForIdle()

        assertEquals(
            listOf("retry"),
            fixture.screen.script.commands
                .map { it.name },
        )
    }

    @Test
    fun `a section with no error has no retry line`() {
        HomeFixture().show(rule)

        page().performScrollToNode(hasAnyDescendant(card(21)))
        rule.onNodeWithText(text(R.string.home_home_refresh_failed)).assertDoesNotExist()
    }

    // The request call to action (HOME-C11, HOME-O3)

    @Test
    fun `the call to action of a signed-in user asks for the requests list`() =
        asksForRequests(R.string.home_home_cta_button)

    @Test
    fun `the call to action of a guest says sign in and asks for the same destination`() =
        asksForRequests(R.string.home_home_cta_sign_in_button, ProfileSummary.Guest)

    private fun asksForRequests(
        label: Int,
        profile: ProfileSummary = ProfileSummary.SignedIn("Ana", null),
    ) {
        val fixture = HomeFixture(profile = profile)
        fixture.show(rule)

        scrollTo(button(text(label))).assertIsEnabled().performClick()

        assertEquals(listOf<Destination>(Destination.RequestsList), fixture.navigator.opened)
    }

    @Test
    fun `offline the call to action is disabled with its note until the server answers`() {
        val fixture = HomeFixture(connection = Connection.OFFLINE)
        fixture.show(rule)

        scrollTo(button(text(R.string.home_home_cta_button))).assertIsNotEnabled()
        rule.onNodeWithText(text(R.string.home_home_cta_offline_note)).assertExists()
        fixture.app.script.state = global(Connection.ONLINE)
        rule.waitForIdle()

        rule.onNode(button(text(R.string.home_home_cta_button))).assertIsEnabled()
        rule.onNodeWithText(text(R.string.home_home_cta_offline_note)).assertDoesNotExist()
    }

    // The page states

    @Test
    fun `offline with nothing saved shows only the offline view, whose retry asks the object`() =
        onlyRetry(HomeStatus.OfflineNothingSaved, DesignR.string.offline_empty_title)

    @Test
    fun `a failed home shows only the error view, whose retry asks the object, and never the code`() =
        onlyRetry(HomeStatus.Failed(ErrorCode.Unauthorized()), R.string.home_home_load_failed)

    private fun onlyRetry(
        status: HomeStatus,
        message: Int,
    ) {
        val fixture = HomeFixture(nothing(status))
        fixture.show(rule)

        rule.onNodeWithText(text(message)).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.home_home_cta_title)).assertDoesNotExist()
        // The profile action and Retry.
        rule.onAllNodes(hasClickAction()).assertCountEquals(2)
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        rule.waitForIdle()
        assertEquals(
            listOf("retry"),
            fixture.screen.script.commands
                .map { it.name },
        )

        fixture.screen.script.state = ready()
        rule.waitForIdle()
        rule.onNodeWithText("Book 1").assertExists()
    }

    @Test
    fun `an empty server shows the message over the call to action`() {
        val fixture = HomeFixture(nothing(HomeStatus.Empty))
        fixture.show(rule)

        rule.onNodeWithText(text(R.string.home_home_empty)).assertIsDisplayed()
        rule.onNode(button(text(R.string.home_home_cta_button))).assertIsDisplayed().performClick()
        assertEquals(listOf<Destination>(Destination.RequestsList), fixture.navigator.opened)
    }

    // Sizes (HOME-C5, HOME-C9)

    private fun cardWidth(): Dp {
        page().performScrollToNode(hasAnyDescendant(card(11)))
        return rule.onNode(card(11)).getBoundsInRoot().width
    }

    private fun assertHero(expected: Dp) {
        val pager = SemanticsMatcher.keyIsDefined(SemanticsProperties.HorizontalScrollAxisRange)
        assertEquals(
            expected.value,
            rule
                .onAllNodes(pager)
                .onFirst()
                .getBoundsInRoot()
                .height.value,
            1f,
        )
    }

    @Test
    fun `on a phone the hero is 620 dp high and the cards 140 dp wide`() {
        HomeFixture().show(rule)
        assertHero(620.dp)
        assertEquals(140f, cardWidth().value, 1f)
    }

    @Test
    @Config(qualifiers = "w834dp-h1194dp")
    fun `on a medium window the hero is 360 dp high and four cards fit`() {
        HomeFixture().show(rule)
        assertHero(360.dp)
        assertEquals((834f - 48 - 3 * 16) / 4, cardWidth().value, 1f)
    }

    @Test
    @Config(qualifiers = "w1194dp-h834dp")
    fun `on an expanded window six cards fit`() {
        HomeFixture().show(rule)
        assertEquals((1194f - 48 - 5 * 16) / 6, cardWidth().value, 1f)
    }

    // The shell

    @Test
    fun `a tap on the current tab scrolls to the top`() {
        val fixture = HomeFixture()
        fixture.show(rule)
        scrollTo(button(text(R.string.home_home_cta_button)))
        rule.onNodeWithText("Book 1").assertDoesNotExist()

        fixture.reselected = TabReselected(1)
        rule.waitForIdle()

        rule.onNodeWithText("Book 1").assertIsDisplayed()
    }

    @Test
    fun `the scroll position survives a recreation`() {
        val restoration = StateRestorationTester(rule)
        HomeFixture().show(rule) { restoration.setContent(it) }
        scrollTo(button(text(R.string.home_home_cta_button)))

        restoration.emulateSavedInstanceStateRestore()

        rule.onNode(button(text(R.string.home_home_cta_button))).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt-$PHONE")
    fun `the screen is in Portuguese on a Portuguese device`() {
        HomeFixture(profile = ProfileSummary.Guest).show(rule)

        rule.onNodeWithContentDescription("Destaque, 1 de 3, Book 1").assertIsDisplayed()
        scrollTo(button("Faça Login para Solicitar")).assertExists()
    }

    @Test
    fun `the entry owns no other destination`() {
        assertNull(HomeFeature().screen(Destination.Library))
        assertNull(HomeFeature().screen(Destination.RequestsList))
    }
}
