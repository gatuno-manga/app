package com.gatuno.features.bookrequests

import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasStateDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFieldState
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.core.ffi.BookRequestRefusal
import com.gatuno.core.ffi.BookRequestSubmitFailure
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.testing.fakes.EmptyBookRequestForm
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val TITLE_LABEL = R.string.book_requests_form_title
private val URL_LABEL = R.string.book_requests_form_url
private val REASON_LABEL = R.string.book_requests_form_reason

/** The request form over the fake object, by its semantics (`REQ-C6` to `REQ-C8`, `REQ-O2`, `REQ-A1`, `REQ-G4`). */
@RunWith(RobolectricTestRunner::class)
class RequestFormScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private lateinit var fixture: RequestsFixture

    private fun show(state: BookRequestFormState = EmptyBookRequestForm) {
        fixture = RequestsFixture(form = state).also { it.show(rule, RequestFormRoute) }
    }

    /** The form over the list, as the add action opens it. */
    private fun openFromTheList() {
        fixture = RequestsFixture(manyRequests(20), ReadyForm).also { it.show(rule) }
        rule.onNodeWithContentDescription(text(R.string.book_requests_create_title)).performClick()
        rule.waitForIdle()
    }

    private fun become(state: BookRequestFormState) {
        fixture.form.script.state = state
        rule.waitForIdle()
    }

    private fun field(label: Int): SemanticsNodeInteraction = rule.onNode(hasSetTextAction() and hasText(text(label)))

    private fun submitButton(): SemanticsNodeInteraction = rule.onNodeWithText(text(R.string.book_requests_form_submit))

    private fun submits(): Int =
        fixture.form.script.names
            .count { it == "submit" }

    private fun assertSays(id: Int) {
        rule.onNodeWithText(text(id)).performScrollTo().assertIsDisplayed()
    }

    private fun assertDoesNotSay(id: Int) = rule.onNodeWithText(text(id)).assertDoesNotExist()

    @Test
    fun `an empty form has three labelled fields, no error and a disabled button`() {
        show()

        listOf(TITLE_LABEL, URL_LABEL, REASON_LABEL).forEach { field(it).assertIsEnabled() }
        assertDoesNotSay(R.string.book_requests_form_title_required)
        assertDoesNotSay(R.string.book_requests_form_url_required)
        submitButton().assertIsNotEnabled()
    }

    @Test
    fun `each empty field shows its example before it has the focus, and not once it is typed in`() {
        show()

        listOf(TITLE, "https://", "Why do you want this book?").forEach { rule.onNodeWithText(it).assertIsDisplayed() }

        field(TITLE_LABEL).performTextInput("x")
        rule.onNodeWithText(TITLE).assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the examples are the frame's in Portuguese`() {
        show()

        listOf(TITLE, "https://", "Por que você quer este livro?").forEach {
            rule.onNodeWithText(it).assertIsDisplayed()
        }
    }

    @Test
    fun `what is typed goes to the core under its field`() {
        show()
        field(TITLE_LABEL).performTextInput(TITLE)
        field(URL_LABEL).performTextInput("https://example.com\n/a")
        field(REASON_LABEL).performTextInput("one\ntwo")
        rule.waitForIdle()

        assertEquals(TITLE, fixture.form.typed(BookRequestField.TITLE))
        assertEquals("https://example.com/a", fixture.form.typed(BookRequestField.URL))
        assertEquals("one\ntwo", fixture.form.typed(BookRequestField.REASON))
    }

    @Test
    fun `a field shows its error once something was typed in it, and no other does`() {
        show()
        field(URL_LABEL).performTextInput("example")
        become(EmptyBookRequestForm.copy(url = "example", urlState = BookRequestFieldState.INVALID))

        assertSays(R.string.book_requests_form_url_invalid)
        assertDoesNotSay(R.string.book_requests_form_title_required)
        submitButton().assertIsNotEnabled()
    }

    @Test
    fun `a required field that is left empty says so`() {
        show()
        field(TITLE_LABEL).performClick()
        assertDoesNotSay(R.string.book_requests_form_title_required)

        field(TITLE_LABEL).performImeAction()
        rule.waitForIdle()
        assertSays(R.string.book_requests_form_title_required)
        assertDoesNotSay(R.string.book_requests_form_url_required)
    }

    @Test
    fun `a text that is too long says the limit of its field`() {
        show()
        listOf(TITLE_LABEL, URL_LABEL, REASON_LABEL).forEach { field(it).performTextInput("x") }
        val long = BookRequestFieldState.TOO_LONG
        become(EmptyBookRequestForm.copy(titleState = long, urlState = long, reasonState = long))

        assertSays(R.string.book_requests_form_title_too_long)
        assertSays(R.string.book_requests_form_url_too_long)
        assertSays(R.string.book_requests_form_reason_too_long)
    }

    @Test
    fun `a ready form is sent by the button`() {
        show(ReadyForm)

        submitButton().assertIsEnabled().performClick()
        rule.waitForIdle()
        assertEquals(1, submits())
    }

    @Test
    fun `while it is sent the button is busy and nothing can be typed or sent`() {
        show(ReadyForm)
        become(ReadyForm.copy(stage = BookRequestFormStage.SUBMITTING))

        rule
            .onNode(
                hasText(text(R.string.book_requests_form_submit)) and
                    hasStateDescription(text(DesignR.string.common_loading)),
            ).assertIsNotEnabled()
            .performClick()
        rule.onNode(hasText(text(TITLE_LABEL))).assertIsNotEnabled()
        assertEquals(0, submits())
    }

    @Test
    fun `each submit failure has its sentence over the form, and the form can be sent again`() {
        show(ReadyForm)
        val sentences =
            mapOf(
                BookRequestSubmitFailure.Offline to R.string.book_requests_form_offline,
                BookRequestSubmitFailure.Forbidden to R.string.book_requests_form_forbidden,
                BookRequestSubmitFailure.Unconfirmed to R.string.book_requests_form_unconfirmed,
                BookRequestSubmitFailure.Other(ErrorCode.Transient()) to R.string.book_requests_form_failed,
                BookRequestSubmitFailure.Other(ErrorCode.Offline()) to R.string.book_requests_form_failed,
                BookRequestSubmitFailure.Other(ErrorCode.TooManyRequests()) to
                    DesignR.string.error_code_too_many_requests,
            )
        sentences.forEach { (failure, sentence) ->
            become(ReadyForm.copy(error = failure))
            assertSays(sentence)
            submitButton().assertIsEnabled()
        }
        assertEquals(0, fixture.backs)
    }

    @Test
    fun `offline the form keeps what was typed`() {
        show()
        field(TITLE_LABEL).performTextInput(TITLE)
        field(URL_LABEL).performTextInput(ADDRESS)
        become(ReadyForm.copy(stage = BookRequestFormStage.SUBMITTING))
        become(ReadyForm.copy(error = BookRequestSubmitFailure.Offline))

        field(TITLE_LABEL).assertTextContains(TITLE)
        field(URL_LABEL).assertTextContains(ADDRESS)
    }

    @Test
    fun `a field the server refused says why, touched or not`() {
        show(ReadyForm)
        val refused = { title: BookRequestRefusal?, url: BookRequestRefusal?, reason: BookRequestRefusal? ->
            become(ReadyForm.copy(error = BookRequestSubmitFailure.Refused(title, url, reason)))
            assertSays(R.string.book_requests_form_refused)
        }

        refused(BookRequestRefusal.EMPTY, BookRequestRefusal.INVALID, BookRequestRefusal.TOO_LONG)
        assertSays(R.string.book_requests_form_title_required)
        assertSays(R.string.book_requests_form_url_invalid)
        assertSays(R.string.book_requests_form_reason_too_long)

        refused(BookRequestRefusal.INVALID, null, null)
        assertSays(R.string.book_requests_form_field_refused)
        assertDoesNotSay(R.string.book_requests_form_url_invalid)
    }

    @Test
    fun `once sent it goes back to the list, which has the request on top and says so once`() {
        openFromTheList()
        fixture.list.script.state = manyRequests(20).let { it.copy(requests = listOf(rejected) + it.requests) }
        become(ReadyForm.copy(stage = BookRequestFormStage.SENT))

        assertEquals(1, fixture.backs)
        rule.onNodeWithText(text(R.string.book_requests_success)).assertIsDisplayed()
        rule.onNode(isHeading() and hasText(TITLE)).assertIsDisplayed()
        assertTrue(fixture.form.script.closed)

        rule.mainClock.advanceTimeBy(SNACKBAR_MS)
        rule.onNodeWithText(text(R.string.book_requests_success)).assertDoesNotExist()
        rule.onNodeWithContentDescription(text(R.string.book_requests_create_title)).performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription(text(DesignR.string.page_back)).performClick()
        rule.waitForIdle()
        rule.onNodeWithText(text(R.string.book_requests_success)).assertDoesNotExist()
    }

    @Test
    fun `an answer that comes while the user leaves does not leave the list too`() {
        openFromTheList()
        rule.mainClock.autoAdvance = false
        rule.runOnUiThread { fixture.controller.popBackStack() }
        rule.mainClock.advanceTimeByFrame()
        fixture.form.script.state = ReadyForm.copy(stage = BookRequestFormStage.SENT)
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertEquals(0, fixture.backs)
        rule.onNode(isHeading() and hasText("Book 1")).assertIsDisplayed()
    }

    @Test
    fun `after process death the new form of the core gets what was typed`() {
        fixture = RequestsFixture()
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content(RequestFormRoute) }
        field(TITLE_LABEL).performTextInput(TITLE)
        field(REASON_LABEL).performTextInput("why")
        rule.waitForIdle()

        fixture.owner = Owner()
        tester.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        assertEquals(2, fixture.requests.forms.size)
        field(TITLE_LABEL).assertTextContains(TITLE)
        assertEquals(TITLE, fixture.form.typed(BookRequestField.TITLE))
        assertEquals("why", fixture.form.typed(BookRequestField.REASON))
    }

    private companion object {
        const val SNACKBAR_MS = 10_000L
    }
}
