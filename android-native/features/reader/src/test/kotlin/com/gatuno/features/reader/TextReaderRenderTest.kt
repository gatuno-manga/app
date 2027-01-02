package com.gatuno.features.reader

import android.app.Application
import android.content.ContextWrapper
import android.content.Intent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.width
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.LineWidthStepper
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperUnit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ffi.TextListItem
import com.gatuno.core.ffi.TextListKind
import com.gatuno.core.ffi.TextSpan
import com.gatuno.core.ids.ImageSource
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.theme.GatunoFontFamilies
import com.gatuno.designsystem.theme.ReaderPalettes
import com.gatuno.testing.layoutOf
import com.gatuno.testing.stringRes
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val LINK = "https://example.com/guests"

/** A document with every block and span kind of the model. */
private val everything =
    listOf(
        TextBlock.Heading(2u, words("The inn")),
        TextBlock.Paragraph(
            listOf(
                TextSpan.Text("Plain "),
                TextSpan.Emphasis(words("leaning ")),
                TextSpan.Strong(words("heavy ")),
                TextSpan.Code("typed"),
                TextSpan.LineBreak,
                TextSpan.Text("next "),
                TextSpan.Link(LinkTarget(LINK), words("guest book")),
            ),
        ),
        TextBlock.ListBlock(TextListKind.Bulleted, listOf(TextListItem(listOf(paragraph("a lantern"))))),
        TextBlock.ListBlock(
            TextListKind.Numbered(-3),
            listOf(TextListItem(listOf(paragraph("knock"))), TextListItem(listOf(paragraph("read")))),
        ),
        TextBlock.Quote(listOf(paragraph("Who comes with winter"))),
        TextBlock.Code("sh", "bell --once\n  again"),
        TextBlock.Rule,
        TextBlock.Image(ImageSource("img/bell.png"), "A bell"),
        paragraph("The last words"),
    )

/** What a text chapter draws, with the reader values applied (`READ-C14`, `READ-C17` to `READ-C19`). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w900dp-h1200dp")
class TextReaderRenderTest {
    @get:Rule
    val rule = createComposeRule()

    private val harness by lazy { TextReaderHarness(rule, ReaderState.Loaded(textChapter(everything))) }

    private fun show(change: (ReaderValues) -> ReaderValues = { it }) {
        // The panel under the text is not part of the document.
        harness.footer = {}
        harness.preferences.script.state = change(harness.defaults())
        harness.width = 900.dp
        harness.height = 1200.dp
        harness.show()
    }

    private fun step(
        value: Int,
        unit: StepperUnit = StepperUnit.DENSITY_PIXELS,
    ) = StepperValue(value.toUByte(), unit, StepLimit.BETWEEN)

    private fun layout(text: String): TextLayoutResult = rule.layoutOf(text)

    private val paragraph = "Plain leaning heavy typed\nnext guest book"

    private fun texts(): List<String> =
        rule
            .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text), useUnmergedTree = true)
            .fetchSemanticsNodes()
            .sortedBy { it.boundsInRoot.top }
            .flatMap { node ->
                node.config
                    .getOrNull(SemanticsProperties.Text)
                    .orEmpty()
                    .map { it.text }
            }

    @Test
    @Config(qualifiers = "pt-w900dp-h1200dp")
    fun in_portuguese_the_heading_of_a_chapter_with_no_title_has_a_comma() {
        val chapter = textChapter(everything).copy(title = null, number = "10.5")
        TextReaderHarness(rule, ReaderState.Loaded(chapter)).show()

        rule.onNodeWithText("Capítulo 10,5").assertExists()
    }

    @Test
    fun every_kind_of_block_is_drawn_under_the_chapter_title_in_document_order() {
        show()

        assertEquals(
            listOf(
                "Chapter 1",
                "The inn",
                paragraph,
                "•",
                "a lantern",
                "-3.",
                "knock",
                "-2.",
                "read",
                "Who comes with winter",
                "bell --once\n  again",
                "The last words",
            ),
            texts().filter { it.isNotEmpty() },
        )
        rule.onNodeWithContentDescription("A bell").assertIsDisplayed()
        assertEquals(listOf("img/bell.png"), harness.screen.images)
    }

    @Test
    fun a_screen_reader_meets_the_blocks_in_document_order() {
        show()
        val order = mutableListOf<String>()

        fun walk(node: androidx.compose.ui.semantics.SemanticsNode) {
            node.config.getOrNull(SemanticsProperties.Text)?.forEach { order += it.text }
            node.config
                .getOrNull(
                    SemanticsProperties.ContentDescription,
                )?.filter { it == "A bell" }
                ?.let { order += it }
            node.children.forEach(::walk)
        }
        walk(rule.onNodeWithTag(TEXT_TAG).fetchSemanticsNode())

        assertEquals(
            listOf("Chapter 1", "The inn", paragraph, "•", "a lantern", "-3.", "knock", "-2.", "read") +
                listOf("Who comes with winter", "bell --once\n  again", "A bell", "The last words"),
            order.filter { it.isNotEmpty() },
        )
    }

    @Test
    fun the_title_and_the_headings_are_headings() {
        show()

        rule.onNodeWithText("Chapter 1").assert(isHeading())
        rule.onNodeWithText("The inn").assert(isHeading())
        rule.onNodeWithText("The last words").assert(!isHeading())
    }

    @Test
    fun the_spans_keep_their_meaning() {
        show()

        val text = layout(paragraph).layoutInput.text
        val styles = text.spanStyles.map { text.text.substring(it.start, it.end) to it.item }
        assertEquals(FontStyle.Italic, styles.first { it.first == "leaning " }.second.fontStyle)
        assertEquals(FontWeight.Bold, styles.first { it.first == "heavy " }.second.fontWeight)
        assertEquals(ReaderPalettes.Padrao.surface, styles.first { it.first == "typed" }.second.background)
        val link = text.getLinkAnnotations(0, text.length).single()
        assertEquals("guest book", text.text.substring(link.start, link.end))
    }

    @Test
    fun the_defaults_are_the_serif_at_19_and_1_8_aligned_left_in_680_dp() {
        show {
            it.copy(
                fontSizeDp = step(19),
                lineHeightTenths = step(18, StepperUnit.TENTHS_OF_FONT_SIZE),
            )
        }

        val style = layout("The last words").layoutInput.style
        assertEquals(GatunoFontFamilies.Literata, style.fontFamily)
        assertEquals(19.sp, style.fontSize)
        assertEquals(1.8.em, style.lineHeight)
        assertEquals(TextAlign.Left, style.textAlign)
        assertEquals(680.dp, rule.onNodeWithText("The last words").getBoundsInRoot().width)
    }

    @Test
    fun each_value_shows_without_opening_the_chapter_again() {
        show()
        val narrow = { rule.onNodeWithText("The last words").getBoundsInRoot().width }

        harness.values =
            harness.defaults().copy(
                fontFamily = ReaderFontFamily.ATKINSON,
                fontSizeDp = step(28),
                lineHeightTenths = step(22, StepperUnit.TENTHS_OF_FONT_SIZE),
                alignment = ReaderTextAlignment.JUSTIFY,
                letterSpacingHundredths = step(5, StepperUnit.HUNDREDTHS_OF_EM),
                lineWidth = LineWidthStepper(LineWidth.Chars(40u), StepLimit.BETWEEN),
            )

        val style = layout("The last words").layoutInput.style
        assertEquals(GatunoFontFamilies.AtkinsonHyperlegible, style.fontFamily)
        assertEquals(28.sp, style.fontSize)
        assertEquals(2.2.em, style.lineHeight)
        assertEquals(TextAlign.Justify, style.textAlign)
        assertEquals(0.05.em, style.letterSpacing)
        harness.values = harness.values.copy(fontSizeDp = step(14))
        assertTrue("${narrow()}", narrow() < 680.dp)
        val width = narrow()
        harness.values = harness.values.copy(lineWidth = LineWidthStepper(LineWidth.Chars(60u), StepLimit.BETWEEN))
        assertTrue(narrow() > width)
        assertEquals(1, harness.screens.size)
    }

    @Test
    fun the_title_follows_a_font_of_the_reader_and_keeps_its_own_with_the_serif() {
        show { it.copy(fontFamily = ReaderFontFamily.ATKINSON) }

        assertEquals(GatunoFontFamilies.AtkinsonHyperlegible, layout("Chapter 1").layoutInput.style.fontFamily)
        harness.values = harness.values.copy(fontFamily = ReaderFontFamily.SERIF)
        assertEquals(GatunoFontFamilies.InknutAntiqua, layout("Chapter 1").layoutInput.style.fontFamily)
    }

    @Test
    fun word_spacing_widens_the_spaces_and_nothing_else() {
        show {
            it.copy(
                letterSpacingHundredths = step(5, StepperUnit.HUNDREDTHS_OF_EM),
                wordSpacingHundredths = step(16, StepperUnit.HUNDREDTHS_OF_EM),
            )
        }

        val text = layout("The last words").layoutInput.text
        val spaced = text.spanStyles.filter { it.item.letterSpacing == 0.21f.em }
        assertEquals(listOf(3 to 4, 8 to 9), spaced.map { it.start to it.end })
    }

    @Test
    fun suppressed_italics_draw_emphasis_upright() {
        show { it.copy(italics = Italics.SUPPRESSED) }

        val text = layout(paragraph).layoutInput.text
        assertTrue(text.spanStyles.none { it.item.fontStyle == FontStyle.Italic })
    }

    @Test
    fun each_reader_theme_colours_the_text_the_quote_and_the_link() {
        show()

        val palettes =
            mapOf(
                ReaderTheme.SEPIA to ReaderPalettes.Sepia,
                ReaderTheme.CREAM to ReaderPalettes.Creme,
                ReaderTheme.HIGH_CONTRAST to ReaderPalettes.AltoContraste,
                ReaderTheme.STANDARD to ReaderPalettes.Padrao,
            )
        for ((theme, palette) in palettes) {
            harness.values = harness.defaults().copy(theme = theme)

            assertEquals(theme.name, palette.text, layout("The last words").layoutInput.style.color)
            assertEquals(theme.name, palette.textSoft, layout("Who comes with winter").layoutInput.style.color)
            val text = layout(paragraph).layoutInput.text
            val link = text.getLinkAnnotations(0, text.length).single().item as androidx.compose.ui.text.LinkAnnotation
            assertEquals(theme.name, palette.accent, link.styles?.style?.color)
        }
    }

    private fun tapTheLink() {
        val bounds = rule.onNodeWithText(paragraph).fetchSemanticsNode().boundsInRoot
        val box = layout(paragraph).getBoundingBox(paragraph.indexOf("guest") + 2)
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            val origin =
                rule
                    .onNodeWithTag(TEXT_TAG)
                    .fetchSemanticsNode()
                    .boundsInRoot.topLeft
            val at = bounds.topLeft + box.center - origin
            down(Offset(at.x, at.y))
            up()
        }
        rule.waitForIdle()
    }

    private val app: Application get() = ApplicationProvider.getApplicationContext()

    @Test
    fun a_tap_on_a_link_starts_a_view_intent_and_shows_no_bars() {
        show()

        tapTheLink()

        val intent = shadowOf(app).nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, intent.action)
        assertEquals(LINK, intent.dataString)
        rule.onNodeWithText("Book").assertDoesNotExist()
    }

    @Test
    fun with_no_app_for_a_link_nothing_happens_and_the_reader_stays() {
        show()
        shadowOf(app).checkActivities(true)

        tapTheLink()

        assertNull(shadowOf(app).nextStartedActivity)
        rule.onNodeWithText("The last words").assertExists()
    }

    @Test
    fun only_web_addresses_are_started() {
        show()

        rule.runOnUiThread {
            openLink(app, LinkTarget("javascript:alert(1)"))
            openLink(app, LinkTarget("file:///etc/hosts"))
            openLink(app, LinkTarget("intent://x#Intent;end"))
        }

        assertNull(shadowOf(app).nextStartedActivity)
    }

    @Test
    fun a_file_that_is_gone_is_told_to_the_reader_object_and_asked_for_again() {
        val harness = TextReaderHarness(rule, ReaderState.Loaded(textChapter(everything)))
        val answers = ArrayDeque(listOf("/nowhere/gone.png", pictureFile(40, 20)))
        harness.prepare = { it.imageAnswer = { answers.removeFirst() } }
        harness.show()

        rule.waitUntil(5_000) { harness.screen.images.size == 2 }
        assertEquals(
            1,
            harness.screen.script.commands
                .count { it.name == "reportImageMissing" },
        )
        assertEquals(
            0,
            harness.screen.script.commands
                .count { it.name == "reportImageUndecodable" },
        )
    }

    @Test
    fun a_file_that_does_not_decode_is_told_to_the_reader_object() {
        val harness = TextReaderHarness(rule, ReaderState.Loaded(textChapter(everything)))
        val broken =
            java.io.File
                .createTempFile("broken", ".png", app.cacheDir)
                .apply { writeText("no picture") }
        harness.prepare = { it.imageAnswer = { broken.path } }
        harness.show()

        rule.waitUntil(5_000) {
            harness.screen.script.commands
                .any { it.name == "reportImageUndecodable" }
        }
        assertNotEquals(0, harness.screen.images.size)
    }

    @Test
    fun a_code_block_follows_the_size_and_the_line_height() {
        show { it.copy(fontSizeDp = step(19), lineHeightTenths = step(18, StepperUnit.TENTHS_OF_FONT_SIZE)) }
        val code = { layout("bell --once\n  again").layoutInput.style }
        assertEquals(16.sp, code().fontSize)
        assertEquals(1.8.em, code().lineHeight)

        harness.values =
            harness.values.copy(
                fontSizeDp = step(28),
                lineHeightTenths = step(22, StepperUnit.TENTHS_OF_FONT_SIZE),
            )

        assertEquals(28 * 16 / 19f, code().fontSize.value, 0.01f)
        assertEquals(2.2.em, code().lineHeight)
    }

    @Test
    fun a_small_picture_is_as_wide_as_its_pixels_and_a_wide_one_as_the_column() {
        show()
        val picture = { rule.onNodeWithContentDescription("A bell").getBoundsInRoot().width }
        assertEquals(40.dp, picture())

        harness.prepare = { it.imageAnswer = { pictureFile(2_000, 500) } }
        rule.runOnUiThread { harness.open() }
        rule.waitForIdle()

        rule.waitUntil(5_000) { picture() == 680.dp }
    }

    @Test
    fun a_second_paragraph_of_an_item_has_no_marker_for_a_screen_reader() {
        val item = TextListItem(listOf(paragraph("first"), paragraph("second")))
        val list = TextBlock.ListBlock(TextListKind.Bulleted, listOf(item))
        val harness = TextReaderHarness(rule, ReaderState.Loaded(textChapter(listOf(list))))
        harness.show()

        rule.onAllNodesWithText("•", useUnmergedTree = true).assertCountEquals(1)
    }

    @Test
    fun each_font_of_the_reader_is_drawn_with_its_own_family() {
        show()
        val families =
            mapOf(
                ReaderFontFamily.SERIF to GatunoFontFamilies.Literata,
                ReaderFontFamily.SANS to GatunoFontFamilies.Manrope,
                ReaderFontFamily.LEXEND to GatunoFontFamilies.Lexend,
                ReaderFontFamily.ATKINSON to GatunoFontFamilies.AtkinsonHyperlegible,
                ReaderFontFamily.OPEN_DYSLEXIC to GatunoFontFamilies.OpenDyslexic,
            )
        for ((font, family) in families) {
            harness.values = harness.defaults().copy(fontFamily = font)

            assertEquals(font.name, family, layout("The last words").layoutInput.style.fontFamily)
        }
    }

    @Test
    fun an_image_that_leaves_the_screen_cancels_the_call_for_its_file() {
        var cancelled = false
        val harness = TextReaderHarness(rule, ReaderState.Loaded(textChapter(everything)))
        harness.prepare = {
            it.imageAnswer = {
                try {
                    awaitCancellation()
                } finally {
                    cancelled = true
                }
            }
        }
        // A loading image never lets the clock rest.
        rule.mainClock.autoAdvance = false
        harness.width = 900.dp
        harness.height = 1200.dp
        harness.show()
        rule.mainClock.advanceTimeBy(1_000)
        assertEquals(false, cancelled)

        rule.runOnUiThread { harness.shown = false }
        rule.mainClock.advanceTimeBy(1_000)

        assertEquals(true, cancelled)
    }

    @Test
    fun a_link_starts_in_a_task_of_its_own() {
        openLink(app, LinkTarget(LINK))

        val flags = shadowOf(app).nextStartedActivity.flags
        assertEquals(Intent.FLAG_ACTIVITY_NEW_TASK, flags and Intent.FLAG_ACTIVITY_NEW_TASK)
    }

    @Test
    fun an_app_that_refuses_the_address_leaves_the_reader() {
        val refusing =
            object : ContextWrapper(app) {
                override fun startActivity(intent: Intent) = throw SecurityException("not exported")
            }

        openLink(refusing, LinkTarget(LINK))
    }

    @Test
    fun a_chapter_too_large_to_parse_says_so_and_goes_back() {
        var backs = 0
        rule.setContent { TextTooLarge { backs++ } }

        rule.onNodeWithText(stringRes(R.string.reader_load_text_too_large)).assertIsDisplayed()
        rule
            .onNodeWithText(stringRes(com.gatuno.designsystem.R.string.error_back))
            .performSemanticsAction(SemanticsActions.OnClick)
        assertEquals(1, backs)
    }
}
