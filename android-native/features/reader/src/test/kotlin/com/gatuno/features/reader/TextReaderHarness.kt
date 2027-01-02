package com.gatuno.features.reader

import android.graphics.Bitmap
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ffi.TextDocument
import com.gatuno.core.ffi.TextFormat
import com.gatuno.core.ffi.TextSpan
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.ids.ImageSource
import com.gatuno.designsystem.reading.shown
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeReader
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.fakes.FakeReaderScreen
import com.gatuno.testing.fakes.readerValues
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

/** A reader object of a text chapter: the page it is at and the files of its images. */
internal class TextScreenFake(
    first: ReaderState,
) : FakeReaderScreen(first) {
    /** The page the object says it is at; `null` is the one the chapter is shown at. */
    var page: UInt? = null
    val images = mutableListOf<String>()
    var imageAnswer: suspend (ImageSource) -> String = { pictureFile(40, 20) }

    /** How many reports asked for the page, which those of a scroll do and the first does not. */
    var pagesAsked = 0

    override fun currentPage(): UInt {
        pagesAsked++
        return page ?: super.currentPage()
    }

    override suspend fun imageFile(reference: ImageSource): String {
        images += reference.value
        return imageAnswer(reference)
    }

    override suspend fun reportImageMissing(reference: ImageSource) =
        script.command<Unit>("reportImageMissing", reference)

    override suspend fun reportImageUndecodable(reference: ImageSource) =
        script.command<Unit>("reportImageUndecodable", reference)

    /** The places of every `textVisible`, first and last. */
    val reports: List<Pair<ReaderPlace, ReaderPlace>>
        get() =
            script.commands
                .filter { it.name == "textVisible" }
                .map { it.arguments[0] as ReaderPlace to it.arguments[1] as ReaderPlace }
}

/** A PNG of [width] by [height] pixels, as a file of Rust would be. */
internal fun pictureFile(
    width: Int,
    height: Int,
): String {
    val file =
        File.createTempFile(
            "text",
            ".png",
            ApplicationProvider.getApplicationContext<android.content.Context>().cacheDir,
        )
    file.outputStream().use { out ->
        Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 100, out)
    }
    return file.path
}

internal fun words(text: String) = listOf<TextSpan>(TextSpan.Text(text))

internal fun paragraph(text: String): TextBlock = TextBlock.Paragraph(words(text))

/** [count] paragraphs, each of which names itself, long enough to scroll through. */
internal fun paragraphs(count: Int): List<TextBlock> =
    (0 until count).map { paragraph("Paragraph $it. " + "The snow fell for three days over the city. ".repeat(3)) }

internal fun textChapter(
    blocks: List<TextBlock>,
    start: ReaderPlace = ReaderPlace(0u, 0u.toUShort()),
    pages: Int = 10,
) = chapter(
    ReaderContentType.TEXT,
    ReaderBody.Text(TextFormat.MARKDOWN, TextDocument(blocks), start),
).copy(pages = List(pages) { ReaderPage(it.toUInt(), null, null, null) })

/**
 * The text reader inside the frame, over the real ViewModel and a fake object. Each of [width],
 * [height], [fontScale] and [values] may change while it is shown.
 */
internal class TextReaderHarness(
    private val rule: ComposeContentTestRule,
    first: ReaderState,
) {
    val screens = mutableListOf<TextScreenFake>()
    val preferences = FakeReaderPreferences()
    var chapterState = first
    var width by mutableStateOf(400.dp)
    var height by mutableStateOf(800.dp)
    var fontScale by mutableFloatStateOf(1f)
    var footer: (@androidx.compose.runtime.Composable () -> Unit)? = null

    /** The composition of the reader; a test takes it away to turn or leave the screen. */
    var shown by mutableStateOf(true)
    var settings = 0
    var backs = 0

    private val core =
        FakeCore().apply {
            reader =
                object : FakeReader() {
                    override fun open(
                        chapterId: ChapterId,
                        page: UInt?,
                    ): ReaderScreen =
                        TextScreenFake(chapterState).also {
                            prepare(it)
                            screens += it
                        }
                }
            preferences = this@TextReaderHarness.preferences
        }

    val screen get() = screens.last()

    /** What is done to each object as it is opened. */
    var prepare: (TextScreenFake) -> Unit = {}

    /** The ViewModel of one open of the chapter. */
    private var viewModel by mutableStateOf<ReaderViewModel?>(null)

    fun open() {
        viewModel =
            ReaderViewModel(core, screenInputsOf(ReaderRoute(CHAPTER))).also {
                it.text.fetchContext = EmptyCoroutineContext
            }
    }

    var values: ReaderValues
        get() = preferences.script.state
        set(value) {
            rule.runOnUiThread { preferences.script.state = value }
            rule.waitForIdle()
        }

    /** Puts the content up in place of the rule, for a test of saved state. */
    var restoration: androidx.compose.ui.test.junit4.StateRestorationTester? = null

    fun show() {
        rule.runOnUiThread { open() }
        val body: @androidx.compose.runtime.Composable () -> Unit = {
            val holder = rememberSaveableStateHolder()
            val current = viewModel
            val density = LocalDensity.current
            GatunoTheme(ThemeChoice.Dark, false) {
                CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale)) {
                    if (current != null && shown) {
                        holder.SaveableStateProvider(current.hashCode()) { Reader(current) }
                    }
                }
            }
        }
        restoration?.setContent(body) ?: rule.setContent(body)
        rule.waitForIdle()
    }

    @androidx.compose.runtime.Composable
    private fun Reader(current: ReaderViewModel) {
        val state by current.state.collectAsState()
        val values by current.values.collectAsState()
        val actions = actionsOf(current)
        val text =
            ReaderSlots(
                text = { chapter, events ->
                    val session = TextSession(current.text, events)
                    val under = footer
                    // With none of its own the reader draws what the app does.
                    if (under == null) {
                        TextReader(chapter, values?.shown(), session)
                    } else {
                        TextReader(chapter, values?.shown(), session, footer = under)
                    }
                },
            )
        Box(Modifier.size(width, height)) { ReaderFrame(state, values?.theme, actions, text) }
    }

    private fun actionsOf(current: ReaderViewModel) =
        ReaderActions(
            onRetry = {},
            onBack = { backs++ },
            onOpenSettings = { settings++ },
            onPageVisible = current::pageVisible,
            onNext = current::next,
            onScrolled = current.scrolled,
        )

    /** Turns the screen: the composition goes and comes back with its saved state and a new size. */
    fun turn() {
        rule.runOnUiThread { shown = false }
        rule.waitForIdle()
        rule.runOnUiThread {
            width = height.also { height = width }
            shown = true
        }
        rule.waitForIdle()
    }

    /** One drag of the finger up by [fraction] of the text, which stops there. */
    fun scroll(fraction: Float = 0.5f) {
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            val distance = (bottom - top) * fraction
            swipe(center.copy(y = center.y + distance / 2), center.copy(y = center.y - distance / 2), 600)
        }
        rule.waitForIdle()
    }

    /** The first words of the paragraph that is across the middle of the screen. */
    fun middle(): String {
        val area = rule.onNodeWithTag(TEXT_TAG).fetchSemanticsNode().boundsInRoot
        val middle = area.center.y
        // A middle that falls in the room above a paragraph belongs to it, as the place that is kept.
        return paragraphNodes().first { (_, bounds) -> bounds.bottom > middle }.first
    }

    private fun paragraphNodes(): List<Pair<String, Rect>> =
        rule
            .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text))
            .fetchSemanticsNodes()
            .mapNotNull { node ->
                val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString { it.text }
                text?.takeIf { it.startsWith("Paragraph") }?.substringBefore('.')?.let { it to node.boundsInRoot }
            }

    fun defaults() = readerValues()
}

/** [FakeReader] that hands out text screens, in [first], and notes what it was asked. */
internal class TextReaderObject(
    var first: ReaderState,
) : FakeReader() {
    val screens = mutableListOf<TextScreenFake>()
    val opened = mutableListOf<com.gatuno.testing.fakes.OpenedReader>()

    /** Told each screen object as it is opened, to script it before the screen uses it. */
    var onScreen: (TextScreenFake) -> Unit = {}

    override fun open(
        chapterId: ChapterId,
        page: UInt?,
    ): ReaderScreen {
        opened +=
            com.gatuno.testing.fakes
                .OpenedReader(chapterId, page)
        return TextScreenFake(first).also {
            screens += it
            onScreen(it)
        }
    }
}
