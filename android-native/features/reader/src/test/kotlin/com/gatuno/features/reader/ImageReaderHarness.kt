package com.gatuno.features.reader

import android.graphics.Bitmap
import android.view.Window
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.DpRect
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.core.ffi.ReaderState
import com.gatuno.designsystem.components.atoms.PAGE_PICTURE_TAG
import com.gatuno.designsystem.image.ImagePaths
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.readSize
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.activity
import com.gatuno.testing.fakes.FakeReaderScreen
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

/** The size of a page as a file, and as the api tells it. */
internal data class Size(
    val width: Int,
    val height: Int,
)

/** A page of 400 by 600 on a screen of 400 by 800: every number of a test reads as a pixel. */
internal val PAGE = Size(400, 600)

/**
 * The image reader over a fake reader object whose pages are files of real sizes. The screen is
 * [width] by [height] pixels, which a test changes to turn it or to resize the window.
 */
internal class ImageReaderHarness(
    private val rule: ComposeContentTestRule,
    private val folder: File,
) {
    val screen = FakeReaderScreen(ReaderState.Loading)
    var width by mutableIntStateOf(400)
    var height by mutableIntStateOf(800)
    var chapter by mutableStateOf(chapterOf(19, startPage = 0))

    /** With the bars of the frame around the list, or the list alone. */
    var framed = false
    var shown by mutableStateOf(true)

    /**
     * The chapter a screen that is built from now on gets, which the one that is there does not see:
     * the new reader object of a new process.
     */
    var reborn: ReaderChapter? = null

    /** The window the reader is drawn in. */
    var window: Window? = null

    /** The real size of each page's file; [PAGE] for one not named. */
    val sizes = mutableMapOf<Int, Size>()

    /** The pages the list told the frame the user is on, in order. */
    val reported = mutableListOf<Int>()
    var taps = 0

    /** How many times the user was said to have moved the pages. */
    var scrolls = 0
    val zoom = ImageZoom()
    private val files = mutableMapOf<Size, String>()

    init {
        screen.pageAnswer = { fileOf(it.toInt()) }
    }

    fun chapterOf(
        pages: Int,
        startPage: Int,
        told: Size? = PAGE,
    ): ReaderChapter =
        between(pages = pages, startPage = startPage).copy(
            pages = List(pages) { ReaderPage(it.toUInt(), told?.width?.toUInt(), told?.height?.toUInt(), null) },
        )

    fun fileOf(page: Int): String {
        val size = sizes[page] ?: PAGE
        return files.getOrPut(size) {
            val file = File(folder, "${size.width}x${size.height}.png")
            val bitmap = Bitmap.createBitmap(size.width, size.height, Bitmap.Config.ARGB_8888)
            file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, QUALITY, it) }
            bitmap.recycle()
            file.path
        }
    }

    @Composable
    fun Content(modifier: Modifier = Modifier) {
        val scope = rememberCoroutineScope()
        val source = { page: Int -> FakePage(screen, page) }
        val pages =
            remember {
                val loader =
                    PageLoader(
                        scope,
                        load = { source(it).readSize(EmptyCoroutineContext) },
                        mayAskAgain = { source(it).mayAskAgain() },
                    )
                ImagePages(loader, zoom, source)
            }
        val born = remember { reborn }
        window = LocalContext.current.activity()?.window
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(NoCovers, EmptyCoroutineContext) {
                Box(modifier.requiredSize(width.dp, height.dp)) {
                    if (shown) Reader(born ?: chapter, pages)
                }
            }
        }
    }

    @Composable
    private fun Reader(
        chapter: ReaderChapter,
        pages: ImagePages,
        modifier: Modifier = Modifier,
    ) {
        if (framed) {
            val actions = ReaderActions(onRetry = {}, onBack = {}, onPageVisible = { reported += it })
            val slots = ReaderSlots(image = { loaded, events -> ImageReader(loaded, pages, events) })
            ReaderFrame(ReaderState.Loaded(chapter), null, actions, slots, modifier)
        } else {
            Box(
                modifier,
            ) { ImageReader(chapter, pages, ReaderContentEvents({ taps++ }, { reported += it }, { scrolls++ })) }
        }
    }

    fun show() {
        rule.setContent { Content() }
        settle()
    }

    fun settle() = rule.waitForIdle()

    val list: SemanticsNodeInteraction get() = rule.onNodeWithTag(PAGE_LIST_TAG)

    /** Moves the pages up by [pixels], or down by a negative number. */
    fun scroll(pixels: Int) {
        list.performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, pixels.toFloat()) }
        settle()
    }

    /** Where page [page] is on the screen, in pixels; its first part for a tall one. */
    fun boundsOf(page: Int): DpRect =
        rule
            .onAllNodesWithTag(pageTag(page), useUnmergedTree = true)[0]
            .getBoundsInRootCompat()

    /** How far into page [page], as a part of its height, the middle of the screen is. */
    fun middleOf(page: Int): Float {
        val bounds = boundsOf(page)
        return (height / 2f - bounds.top.value) / (bounds.bottom - bounds.top).value
    }

    fun picturesOf(page: Int): Int =
        rule
            .onAllNodes(
                hasTestTag(PAGE_PICTURE_TAG) and hasAnyAncestor(hasTestTag(pageTag(page))),
                useUnmergedTree = true,
            ).fetchSemanticsNodes()
            .size

    val asked: List<Int> get() = screen.pageRequests.map { it.toInt() }

    fun middle(): Offset = Offset(width / 2f, height / 2f)

    private companion object {
        const val QUALITY = 100
    }
}

private fun SemanticsNodeInteraction.getBoundsInRootCompat(): DpRect {
    val node = fetchSemanticsNode()
    val density = node.layoutInfo.density
    return with(density) {
        val at = node.positionInRoot
        DpRect(
            at.x.toDp(),
            at.y.toDp(),
            (at.x + node.size.width).toDp(),
            (at.y + node.size.height).toDp(),
        )
    }
}

/** The page of the fake object, as `ScreenPage` asks the real one. */
internal class FakePage(
    private val screen: FakeReaderScreen,
    private val page: Int,
) : com.gatuno.designsystem.image.PageSource {
    override suspend fun file(): String = screen.pageFile(page.toUInt())

    override suspend fun mayAskAgain(): Boolean = screen.mayAskPageAgain(page.toUInt())

    override suspend fun missing() = screen.reportPageMissing(page.toUInt())

    override suspend fun undecodable() = screen.reportPageUndecodable(page.toUInt())
}

private object NoCovers : ImagePaths {
    override suspend fun path(resource: ImageResource): String = error("No cover is drawn")
}
