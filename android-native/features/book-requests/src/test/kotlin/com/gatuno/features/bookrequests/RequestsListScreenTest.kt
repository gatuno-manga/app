package com.gatuno.features.bookrequests

import android.app.Application
import android.content.Intent
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.BookRequestFailure
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.core.ffi.BookRequestMore
import com.gatuno.core.ffi.BookRequestSource
import com.gatuno.core.ffi.BookRequestStatus
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.components.molecules.LocalOfflineBannerClaims
import com.gatuno.designsystem.components.molecules.OfflineBannerClaims
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.testing.fakes.LoadingBookRequests
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** More than the indicator of a pull stays with no load to wait for. */
private const val INDICATOR_MS = 2_000L

private val Broken = BookRequestFailure.Other(ErrorCode.Transient())

/** The requests list over the fake object, by its semantics (`REQ-C1`, `REQ-C3` to `REQ-C5`, `REQ-A1` to `REQ-A3`). */
@RunWith(RobolectricTestRunner::class)
class RequestsListScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private lateinit var fixture: RequestsFixture

    private fun show(state: BookRequestListState) {
        fixture = RequestsFixture(state).also { it.show(rule) }
    }

    private fun become(state: BookRequestListState) {
        fixture.list.script.state = state
        rule.waitForIdle()
    }

    private fun link(address: String) =
        rule.onNodeWithContentDescription(text(R.string.book_requests_card_link, address))

    private fun startedUrl(): String? =
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).nextStartedActivity?.let {
            assertEquals(Intent.ACTION_VIEW, it.action)
            it.dataString
        }

    private fun retries(): Int =
        fixture.list.script.names
            .count { it == "retry" }

    private fun loads(): Int =
        fixture.list.script.names
            .count { it == "loadMore" }

    @Test
    fun `a card says all there is about a request`() {
        show(listOfRequests(rejected))

        rule.onNode(isHeading() and hasText(TITLE)).assert(hasText(text(R.string.book_requests_status_rejected)))
        link(ADDRESS).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.book_requests_card_reason, "To read it all")).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.book_requests_card_rejection, "Already in the library")).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.book_requests_card_date, "Nov 12, 2026")).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `a card is in Portuguese, its date too`() {
        show(listOfRequests(rejected))

        rule.onNodeWithText("Rejeitado").assertExists()
        rule.onNodeWithText("Pedido em 12 de nov. de 2026").assertIsDisplayed()
    }

    @Test
    fun `a card says nothing of what a request does not have`() {
        show(listOfRequests(request(1).copy(createdAtMillis = null)))

        rule.onNodeWithText(text(R.string.book_requests_card_reason, ""), substring = true).assertDoesNotExist()
        rule.onNodeWithText(text(R.string.book_requests_card_rejection, ""), substring = true).assertDoesNotExist()
        rule.onNodeWithText(text(R.string.book_requests_card_date, ""), substring = true).assertDoesNotExist()
    }

    @Test
    fun `each status is a word`() {
        val names =
            mapOf(
                BookRequestStatus.PENDING to R.string.book_requests_status_pending,
                BookRequestStatus.APPROVED to R.string.book_requests_status_approved,
                BookRequestStatus.REJECTED to R.string.book_requests_status_rejected,
                BookRequestStatus.UNKNOWN to R.string.book_requests_status_unknown,
            )
        show(LoadingBookRequests)
        BookRequestStatus.entries.forEach {
            become(listOfRequests(request(1).copy(status = it)))
            rule.onNodeWithText(text(names.getValue(it))).assertIsDisplayed()
        }
    }

    @Test
    fun `the address is a 48 dp target named as a link that says what a tap does`() {
        show(listOfRequests(rejected))

        val node = link(ADDRESS).assertHeightIsAtLeast(48.dp).fetchSemanticsNode()
        val click = node.config[SemanticsActions.OnClick]
        assertEquals(text(R.string.book_requests_card_open), click.label)
        // One node: the text under it is not read a second time.
        rule.onNodeWithText(ADDRESS).assertDoesNotExist()
    }

    @Test
    fun `a tap on the address views it in another app`() {
        show(listOfRequests(rejected))

        link(ADDRESS).performClick()
        assertEquals(ADDRESS, startedUrl())
    }

    @Test
    fun `an address the core gave no link for is plain text with nothing to tap`() {
        val refused = "https://ana@example.com/"
        show(listOfRequests(rejected.copy(url = refused, link = null)))

        link(refused).assertDoesNotExist()
        rule.onNodeWithText(refused).assertIsDisplayed().assertHasNoClickAction()
    }

    @Test
    fun `the first load is said once and shows no request`() {
        show(LoadingBookRequests)

        rule.onNodeWithContentDescription(text(DesignR.string.common_loading)).assertIsDisplayed()
        rule.onNode(isHeading() and hasText(TITLE)).assertDoesNotExist()
    }

    @Test
    fun `with no request the button asks for the form, as the add action does`() {
        show(listOfRequests())

        rule.onNodeWithText(text(R.string.book_requests_empty)).assertIsDisplayed()
        rule.onNode(hasClickAction() and hasText(text(R.string.book_requests_create_title))).performClick()
        assertEquals(listOf<Destination>(Destination.RequestForm), fixture.opened)
    }

    @Test
    fun `the add action has a name and opens the form`() {
        show(listOfRequests(rejected))

        rule.onNodeWithContentDescription(text(R.string.book_requests_create_title)).performClick()
        rule.waitForIdle()
        assertEquals(listOf<Destination>(Destination.RequestForm), fixture.opened)
        assertEquals(1, fixture.requests.forms.size)
    }

    @Test
    fun `a failed load says why and retries`() {
        show(listOfRequests(load = BookRequestLoad.Failed(Broken)))

        rule.onNodeWithText(text(R.string.book_requests_load_failed)).assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(1, retries())
    }

    @Test
    fun `only an untrusted certificate offers to restart the app`() {
        val restart = text(DesignR.string.error_restart)
        show(listOfRequests(load = BookRequestLoad.Failed(Broken)))
        rule.onNodeWithText(restart).assertDoesNotExist()

        become(listOfRequests(load = BookRequestLoad.Failed(BookRequestFailure.Other(ErrorCode.Tls()))))
        rule.onNodeWithText(text(DesignR.string.error_tls_install), substring = true).assertIsDisplayed()
        rule.onNodeWithText(restart).performClick()

        assertEquals(listOf(Relaunch.SAME_PLACE), fixture.relaunches)
    }

    @Test
    fun `each failure has its own sentence`() {
        show(LoadingBookRequests)
        val sentences =
            mapOf(
                BookRequestFailure.Forbidden to R.string.book_requests_forbidden,
                BookRequestFailure.Other(ErrorCode.ServerException()) to DesignR.string.error_code_server_error,
                BookRequestFailure.Other(ErrorCode.Tls()) to DesignR.string.error_code_tls,
                BookRequestFailure.Other(ErrorCode.Offline()) to R.string.book_requests_load_failed,
            )
        sentences.forEach { (failure, sentence) ->
            become(listOfRequests(load = BookRequestLoad.Failed(failure)))
            rule.onNodeWithText(text(sentence), substring = true).assertIsDisplayed()
        }
    }

    @Test
    fun `offline, the strip says that the saved requests show`() {
        val claims = OfflineBannerClaims()
        val fixture = RequestsFixture()
        rule.setContent {
            CompositionLocalProvider(LocalOfflineBannerClaims provides claims) { fixture.Content(RequestsListRoute) }
        }
        rule.waitForIdle()

        assertEquals("Offline: showing saved requests", claims.message?.let(::stringRes))
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the words of the strip are the frame's in Portuguese`() {
        assertEquals("Offline: mostrando pedidos salvos", stringRes(R.string.book_requests_offline_banner))
    }

    @Test
    fun `offline with nothing saved says so and retries`() {
        show(listOfRequests(load = BookRequestLoad.Failed(BookRequestFailure.Offline)))

        rule.onNodeWithText(text(DesignR.string.offline_empty_title)).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.book_requests_nothing_saved)).assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(1, retries())
    }

    @Test
    fun `saved requests are listed and ask for no page`() {
        val saved = manyRequests(3, BookRequestLoad.Ready(BookRequestMore.UNKNOWN))
        show(saved.copy(source = BookRequestSource.SAVED))

        rule.onNode(isHeading() and hasText("Book 1")).assertIsDisplayed()
        assertEquals(0, loads())
    }

    @Test
    fun `a refresh that failed keeps the requests and says so wherever the list is`() {
        show(manyRequests(20))
        rule.onNode(hasScrollToIndexAction()).performScrollToIndex(15)
        become(manyRequests(20, BookRequestLoad.Failed(Broken)))

        rule.onNodeWithText(text(R.string.book_requests_refresh_failed)).assertIsDisplayed()
        rule.onNode(isHeading() and hasText("Book 16")).assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(1, retries())
    }

    @Test
    fun `the next page is asked for near the end, once, and not before`() {
        show(manyRequests(20, Available))
        assertEquals(0, loads())

        rule.onNode(hasScrollToIndexAction()).performScrollToIndex(17)
        rule.waitForIdle()
        assertEquals(1, loads())

        become(manyRequests(20, BookRequestLoad.LoadingMore))
        rule.onNode(hasScrollToIndexAction()).performScrollToIndex(20)
        rule.onNodeWithContentDescription(text(DesignR.string.common_loading)).assertIsDisplayed()
        become(manyRequests(40, Available))
        assertEquals(1, loads())
        rule.onNode(hasScrollToIndexAction()).performScrollToIndex(38)
        rule.waitForIdle()
        assertEquals(2, loads())
    }

    @Test
    fun `a page shorter than the screen goes on by itself`() {
        show(manyRequests(2, Available))
        assertEquals(1, loads())
    }

    @Test
    fun `a next page that failed says so under the requests and is asked for by a tap only`() {
        show(manyRequests(2, BookRequestLoad.MoreFailed(BookRequestFailure.Offline)))

        rule.onNodeWithText(text(R.string.book_requests_offline)).assertIsDisplayed()
        assertEquals(0, loads())
        rule.onNodeWithText(text(DesignR.string.error_retry)).performScrollTo().performClick()
        assertEquals(1, retries())
        become(manyRequests(2, BookRequestLoad.MoreFailed(Broken)))
        rule.onNodeWithText(text(R.string.book_requests_more_failed)).assertIsDisplayed()
    }

    @Test
    fun `a pull refreshes the requests, and also the view with none`() {
        show(manyRequests(3))
        val page = hasScrollToIndexAction()
        rule.onNode(page).performTouchInput { swipeDown() }
        rule.waitForIdle()
        assertEquals(listOf("refresh"), fixture.list.script.names)
        rule.mainClock.advanceTimeBy(INDICATOR_MS)

        become(listOfRequests())
        // From the top of the page, far from the sentence.
        rule.onNode(page).performTouchInput { swipeDown() }
        rule.waitForIdle()
        assertEquals(listOf("refresh", "refresh"), fixture.list.script.names)
    }

    @Test
    fun `a new request shows at the top without a scroll`() {
        show(manyRequests(20))
        become(manyRequests(20).let { it.copy(requests = listOf(rejected) + it.requests) })

        rule.onNode(isHeading() and hasText(TITLE)).assertIsDisplayed()
    }

    @Test
    fun `back leaves the list, by a button with a name`() {
        show(listOfRequests(rejected))

        val back = hasContentDescription(text(DesignR.string.page_back))
        val button = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
        rule.onNode(back and button).performClick()
        assertEquals(1, fixture.backs)
    }

    @Test
    fun `the address is not called a button`() {
        show(listOfRequests(rejected))

        assertFalse(link(ADDRESS).fetchSemanticsNode().config.contains(SemanticsProperties.Role))
        assertTrue(text(R.string.book_requests_card_link, "").startsWith("Link"))
    }
}
