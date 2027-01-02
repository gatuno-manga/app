package com.gatuno.features.home

import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.DeviceConfigurationOverride
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.WindowInsets
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.down
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.up
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type.navigationBars
import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.CardReading
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.HomeRetry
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
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val AVATAR = "https://example.com/avatars/1.png"
private const val PHONE = "w390dp-h844dp"

/** A medium window so low that every message of the page scrolls, and so fills it to its end. */
private const val SHORT_MEDIUM = "w834dp-h180dp"
private val SHORT_HEIGHT = 180.dp
private const val GESTURE_PX = 24
private val LONG = "Two classmates find out that they share the same secret. ".repeat(6)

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
    fun `a card of each row says how far the reader is, and changes with the state`() {
        val at = CardReading.Chapter(number = 2.0, total = 3u)
        val fixture =
            HomeFixture(
                ready().copy(
                    continueReading = shown(book(1).copy(reading = at)),
                    latestUpdates = shown(book(2).copy(reading = CardReading.Finished), sort = UPDATED),
                    recentlyAdded = shown(book(3).copy(reading = at.copy(total = null)), sort = ADDED),
                ),
            )
        fixture.show(rule)

        scrollTo(hasContentDescription(spoken(1, "Chapter 2 of 3"))).assertExists()
        scrollTo(hasContentDescription(spoken(2, "Completed"))).assertExists()
        scrollTo(hasContentDescription(spoken(3, "Chapter 2"))).assertExists()

        fixture.screen.script.state =
            ready().copy(continueReading = shown(book(1).copy(reading = at.copy(number = 3.0))))
        rule.waitForIdle()

        scrollTo(hasContentDescription(spoken(1, "Chapter 3 of 3"))).assertExists()
    }

    private fun spoken(
        number: Int,
        reading: String,
    ) = "Book $number, ${text(DesignR.string.book_type_manga)}, $reading"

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

    /** A screen reader reads every node inside the button, so the label must not be one beside the name. */
    private fun assertViewAllIsSpokenOnce(
        label: String,
        name: String,
    ) {
        assertEquals(label, text(R.string.home_home_view_all))
        HomeFixture().show(rule)

        scrollTo(button(name)).assertExists()

        val inside = hasAnyAncestor(hasClickAction() and hasAnyDescendant(hasContentDescription(name)))
        rule.onAllNodes(inside and hasContentDescription(name), useUnmergedTree = true).assertCountEquals(1)
        rule.onAllNodes(inside and hasText(label, substring = true), useUnmergedTree = true).assertCountEquals(0)
        rule.onNode(button(name)).assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.Text))
    }

    @Test
    fun `View all is spoken once with its section`() = assertViewAllIsSpokenOnce("View all", "View all, Latest updates")

    @Test
    @Config(qualifiers = "+pt")
    fun `View all is spoken once with its section in Portuguese`() =
        assertViewAllIsSpokenOnce("Ver tudo", "Ver tudo, " + text(R.string.home_home_latest_updates_title))

    @Test
    fun `View all of continue reading opens the reading history and is named after the row`() {
        val fixture = HomeFixture()
        fixture.show(rule)

        val name = text(R.string.home_home_view_all_of, text(R.string.home_home_continue_reading_title))
        scrollTo(button(name)).assertHasClickAction().performClick()

        assertEquals(listOf<Destination>(Destination.LatestReads), fixture.navigator.opened)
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
        assertAnnounced(text(R.string.home_home_refresh_failed))
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        rule.waitForIdle()

        assertEquals(
            listOf("retry"),
            fixture.screen.script.commands
                .map { it.name },
        )
    }

    /** The live region is the node that holds the text: TalkBack reads no other when it appears. */
    private fun assertAnnounced(message: String) {
        val polite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        rule.onNode(hasText(message) and polite, useUnmergedTree = true).assertExists()
    }

    private fun assertRetry(state: String?) {
        val described =
            if (state == null) {
                SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription)
            } else {
                SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, state)
            }
        rule.onNode(button(text(DesignR.string.error_retry))).assert(described)
    }

    @Test
    fun `a throttled section and a throttled page say why (#973)`() {
        val why = HomeSectionError.Failed(ErrorCode.TooManyRequests())
        val state = ready().copy(latestUpdates = shown(book(21), sort = UPDATED, error = why))
        val fixture = HomeFixture(state)
        fixture.show(rule)

        page().performScrollToNode(hasAnyDescendant(card(21)))
        rule.onNode(card(21)).assertExists()
        assertAnnounced(text(DesignR.string.error_code_too_many_requests))

        fixture.screen.script.state = nothing(HomeStatus.Failed(ErrorCode.TooManyRequests()))
        rule.waitForIdle()

        assertAnnounced(text(DesignR.string.error_code_too_many_requests))
        rule.onNode(button(text(DesignR.string.error_retry))).assertExists()
    }

    @Test
    fun `the Retry of a section is busy while its load runs and the message stays`() {
        val state = ready().copy(latestUpdates = shown(book(21), sort = UPDATED, error = HomeSectionError.Offline))
        val fixture = HomeFixture(state)
        fixture.show(rule)
        page().performScrollToNode(hasAnyDescendant(card(21)))
        assertRetry(null)

        val running = state.latestUpdates.copy(retry = HomeRetry.RUNNING)
        fixture.screen.script.state = state.copy(latestUpdates = running)
        rule.waitForIdle()

        assertRetry(text(DesignR.string.common_loading))
        rule.onNodeWithText(text(R.string.home_home_refresh_failed)).assertExists()
        rule.onNode(button(text(DesignR.string.error_retry))).assertIsNotEnabled()
    }

    @Test
    fun `the Retry of the offline and of the failed page is busy while either list is loaded again`() {
        val fixture = HomeFixture(nothing(HomeStatus.OfflineNothingSaved))
        fixture.show(rule)
        val running = hidden().copy(error = HomeSectionError.Offline, retry = HomeRetry.RUNNING)

        listOf(HomeStatus.OfflineNothingSaved, HomeStatus.Failed(ErrorCode.ServerException())).forEach { status ->
            val page = nothing(status)
            for (busy in listOf(page.copy(latestUpdates = running), page.copy(recentlyAdded = running))) {
                fixture.screen.script.state = page
                rule.waitForIdle()
                assertRetry(null)
                fixture.screen.script.state = busy
                rule.waitForIdle()
                assertRetry(text(DesignR.string.common_loading))
            }
        }
    }

    @Test
    fun `the page that says why it has nothing is announced`() {
        val fixture = HomeFixture(nothing(HomeStatus.Empty))
        fixture.show(rule)
        assertAnnounced(text(R.string.home_home_empty))

        fixture.screen.script.state = nothing(HomeStatus.Failed(ErrorCode.ServerException()))
        rule.waitForIdle()
        assertAnnounced(text(R.string.home_home_load_failed))

        fixture.screen.script.state = nothing(HomeStatus.OfflineNothingSaved)
        rule.waitForIdle()
        assertAnnounced(text(DesignR.string.offline_empty_title))
        assertAnnounced(text(DesignR.string.offline_empty_message))
    }

    // A silent refresh (HOME-C10)

    private fun refreshed(vararg numbers: Int) = ready().copy(latestUpdates = shown(*books(*numbers), sort = UPDATED))

    private fun books(vararg numbers: Int) = numbers.map { book(it) }.toTypedArray()

    private fun left(number: Int) =
        rule
            .onNode(card(number))
            .getBoundsInRoot()
            .left.value

    private fun row(vararg numbers: Int): HomeFixture {
        val fixture = HomeFixture(refreshed(*numbers))
        fixture.show(rule)
        page().performScrollToNode(hasAnyDescendant(card(numbers.first())))
        return fixture
    }

    @Test
    fun `a row that rests at its start shows the book a refresh puts first`() {
        val fixture = row(21, 22, 23, 24, 25, 26)
        val start = left(21)

        fixture.screen.script.state = refreshed(27, 21, 22, 23, 24, 25)
        rule.waitForIdle()

        rule.onNode(card(27)).assertIsDisplayed()
        assertEquals(start, left(27), 1f)
    }

    @Test
    fun `a row that was scrolled keeps its books in place when a refresh puts one before them`() {
        val fixture = row(21, 22, 23, 24, 25, 26)
        rule
            .onNode(hasScrollToNodeAction() and hasAnyDescendant(card(21)) and !hasAnyDescendant(isHeading()))
            .performScrollToIndex(2)
        rule.waitForIdle()
        val before = left(23)

        fixture.screen.script.state = refreshed(27, 21, 22, 23, 24, 25)
        rule.waitForIdle()

        assertEquals(before, left(23), 1f)
    }

    @Test
    fun `a refresh under a finger opens the book that was pressed and not the one that took its place`() {
        val fixture = row(21, 22, 23)
        rule.onNode(card(21)).performTouchInput { down(center) }

        fixture.screen.script.state = refreshed(27, 21, 22)
        rule.waitForIdle()
        rule.onRoot().performTouchInput { up() }
        rule.waitForIdle()

        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(21))), fixture.navigator.opened)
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

    /** The row cuts what leaves its sides, and the ring of a focused card is 4 dp outside the card. */
    @Test
    @Config(qualifiers = "w834dp-h1194dp")
    fun `on a medium window the row starts at the edge and has room for the focus ring of its first card`() {
        HomeFixture().show(rule)
        cardWidth()
        val row = hasAnyDescendant(card(11)) and hasScrollToNodeAction()
        val cards = rule.onAllNodes(row).onLast().getBoundsInRoot()
        assertEquals(
            24f,
            rule
                .onNode(card(11))
                .getBoundsInRoot()
                .left.value,
            0.5f,
        )
        assertEquals(20f, cards.left.value, 0.5f)
        assertEquals(834f - 20, cards.right.value, 0.5f)
    }

    @Test
    @Config(qualifiers = "w1194dp-h834dp")
    fun `on an expanded window six cards fit`() {
        HomeFixture().show(rule)
        assertEquals((1194f - 48 - 5 * 16) / 6, cardWidth().value, 1f)
    }

    @Test
    @Config(qualifiers = "w1194dp-h834dp")
    fun `on an expanded window the hero is 360 dp high between the edges with the texts beside the cover`() {
        HomeFixture().show(rule)
        assertHero(360.dp)

        val hero = heroBounds()
        assertEquals(1194f - 2 * 24, hero.width.value, 1f)
        val title = rule.onNodeWithText("Book 1").getBoundsInRoot()
        // The cover is 160 dp wide in a panel with 32 dp of padding, and the texts start 32 dp after it.
        assertTrue("the title starts at ${title.left}", title.left > hero.left + 160.dp)
        assertHeroFits()
    }

    @Test
    fun `at font scale 200 the hero of a phone grows and holds its texts`() = assertLargeHero(620.dp)

    @Test
    @Config(qualifiers = "w834dp-h1194dp")
    fun `at font scale 200 the hero of a medium window grows and holds its texts`() = assertLargeHero(360.dp)

    @Test
    @Config(qualifiers = "w1194dp-h834dp")
    fun `at font scale 200 the hero of an expanded window grows and holds its texts`() = assertLargeHero(360.dp)

    private fun assertLargeHero(height: Dp) {
        RuntimeEnvironment.setFontScale(2f)
        val long = book(1, title = "The Very Long Title of a Book That Needs Two Lines").copy(description = LONG)
        HomeFixture(ready().copy(featured = shown(long, book(2)))).show(rule)

        assertTrue("the hero grows", heroBounds().height > height)
        assertHeroFits()
    }

    private fun heroBounds() =
        rule
            .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.HorizontalScrollAxisRange))
            .onFirst()
            .getBoundsInRoot()

    /** The heading and "Read now" are whole inside the hero, and the button ends above the indicator. */
    private fun assertHeroFits() {
        val hero = heroBounds()
        val heading = rule.onNode(isHeading() and hasContentDescription("Featured", substring = true))
        val button = rule.onNode(button(text(R.string.home_home_featured_read_now)))
        val dots = rule.onNode(hasContentDescription("Slide 1", substring = true)).getBoundsInRoot()
        assertTrue("the title is cut", heading.getBoundsInRoot().top >= hero.top)
        assertTrue("the button is under the dots", button.getBoundsInRoot().bottom <= dots.top)
        assertTrue("the button is squeezed", button.getBoundsInRoot().height >= 48.dp)
    }

    // The gesture area beside the rail

    private fun showOverGestureArea(status: HomeStatus): Dp {
        val insets = WindowInsetsCompat.Builder().setInsets(navigationBars(), Insets.of(0, 0, 0, GESTURE_PX)).build()
        val fixture = HomeFixture(nothing(status))
        fixture.show(rule) { content ->
            rule.setContent { DeviceConfigurationOverride(DeviceConfigurationOverride.WindowInsets(insets), content) }
        }
        val scroll = rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange))
        return scroll.getBoundsInRoot().bottom
    }

    private fun assertEndsAboveGestureArea(status: HomeStatus) {
        val bottom = showOverGestureArea(status)
        val gestures = with(rule.density) { GESTURE_PX.toDp() }
        assertTrue("$status ends at $bottom", bottom <= SHORT_HEIGHT - gestures + 1.dp)
    }

    @Test
    @Config(qualifiers = SHORT_MEDIUM)
    fun `beside the rail the empty page ends above the gesture area`() = assertEndsAboveGestureArea(HomeStatus.Empty)

    @Test
    @Config(qualifiers = SHORT_MEDIUM)
    fun `beside the rail the offline page ends above the gesture area`() =
        assertEndsAboveGestureArea(HomeStatus.OfflineNothingSaved)

    @Test
    @Config(qualifiers = SHORT_MEDIUM)
    fun `beside the rail the failed page ends above the gesture area`() =
        assertEndsAboveGestureArea(HomeStatus.Failed(ErrorCode.ServerException()))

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
        scrollTo(button("Entrar para pedir")).assertExists()
    }

    @Test
    fun `the entry owns no other destination`() {
        assertNull(HomeFeature().screen(Destination.Library))
        assertNull(HomeFeature().screen(Destination.RequestsList))
    }
}
