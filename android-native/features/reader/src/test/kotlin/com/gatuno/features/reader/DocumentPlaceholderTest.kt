package com.gatuno.features.reader

import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderDocumentFormat
import com.gatuno.core.ffi.ReaderState
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import com.gatuno.designsystem.R as DesignR

@RunWith(RobolectricTestRunner::class)
class DocumentPlaceholderTest {
    @get:Rule
    val rule = createComposeRule()

    private var backs = 0

    private fun show(chapter: ReaderChapter) {
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { DocumentPlaceholder(chapter, { backs++ }) } }
    }

    private fun document(format: ReaderDocumentFormat) =
        chapter(ReaderContentType.DOCUMENT, ReaderBody.Document(format, 1024u))

    private fun formatLine(name: String) =
        stringRes(R.string.reader_reading_deferred_document_format).replace("%1\$s", name)

    private val message get() = stringRes(R.string.reader_reading_deferred_document_message)
    private val back get() = stringRes(DesignR.string.error_back)

    @Test
    fun a_pdf_shows_the_message_the_format_in_upper_case_and_back() {
        show(document(ReaderDocumentFormat.PDF))

        rule.onNodeWithText(message).assertIsDisplayed()
        rule.onNodeWithText(formatLine("PDF")).assertIsDisplayed()
        rule.onNodeWithText(back).assertIsDisplayed()
    }

    @Test
    fun an_epub_shows_its_format() {
        show(document(ReaderDocumentFormat.EPUB))

        rule.onNodeWithText(formatLine("EPUB")).assertIsDisplayed()
    }

    @Test
    fun a_chapter_with_no_format_shows_unknown() {
        show(chapter(ReaderContentType.DOCUMENT))

        val unknown = stringRes(R.string.reader_reading_deferred_document_format_unknown)
        rule.onNodeWithText(formatLine(unknown)).assertIsDisplayed()
    }

    @Test
    fun the_message_comes_before_the_format_and_the_button() {
        show(document(ReaderDocumentFormat.PDF))

        val top = { text: String ->
            rule
                .onNodeWithText(text)
                .fetchSemanticsNode()
                .boundsInRoot.top
        }
        val format = formatLine("PDF")
        assertTrue(top(message) < top(format))
        assertTrue(top(format) < top(back))
    }

    @Test
    fun back_is_a_button_of_at_least_48dp_named_by_its_text_and_calls_back() {
        show(document(ReaderDocumentFormat.PDF))

        rule
            .onNodeWithText(back)
            .assert(hasClickAction())
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        assertEquals(1, backs)
    }

    @Test
    fun the_icon_is_not_in_the_semantics_tree() {
        show(document(ReaderDocumentFormat.PDF))

        rule.onNodeWithText(message).assertIsDisplayed()
        rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ContentDescription)).assertCountEquals(0)
    }

    @Test
    fun the_frame_hosts_the_placeholder_for_the_document_type_and_no_reader() {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ReaderFrame(
                    state = ReaderState.Loaded(document(ReaderDocumentFormat.EPUB)),
                    theme = null,
                    actions = ReaderActions({}, { backs++ }),
                    slots = ReaderSlots(document = { shown, _ -> DocumentPlaceholder(shown) { backs++ } }),
                )
            }
        }

        rule.onNodeWithText(message).assertIsDisplayed()
        rule.onNodeWithText(back).performClick()
        assertEquals(1, backs)
    }
}
