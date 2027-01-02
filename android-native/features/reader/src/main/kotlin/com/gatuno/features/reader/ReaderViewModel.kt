package com.gatuno.features.reader

import androidx.lifecycle.viewModelScope
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderScreen
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.stream.readerValues
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.image.readSize
import com.gatuno.designsystem.reading.setting
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** Nothing moves the chapter from now on, and what waits of it is sent at once. */
private fun leave(open: ReaderScreen) {
    try {
        open.leave()
    } catch (_: ErrorCode) {
        // The core refuses every command: there is nothing to send.
    }
}

/** A neighbour the reader goes to: what the screen is asked to open, once. */
data class Departure(
    val chapterId: ChapterId,
)

/**
 * The ViewModel of the reader frame (#474), scoped to the back-stack entry of the reader
 * destination. It opens one reader object from the chapter id and the page of the route, shows
 * its state and finishes and closes it when the entry leaves the back stack. It keeps no chapter
 * state of its own: the frame draws [state], and the readers inside it take plain state.
 *
 * What is saved is the route, with the page the user is on ([pageVisible]); after process death
 * the ViewModel is built again from it and opens a new object.
 *
 * Previous and Next chapter (`READ-C12`) push a new reader, so this one stays under it with its
 * object. [next] and [previous] only say, in [leaving], which chapter the screen has to open.
 */
class ReaderViewModel(
    core: Core,
    inputs: ScreenInputs<ReaderRoute>,
) : ScreenViewModel<ReaderRoute>(core, inputs) {
    private val screen =
        handle(
            create = { route -> OpenReader(core.reader().open(ChapterId(route.chapterId), route.firstPage())) },
            current = { it.screen.state() },
            updates = { it.screen.states() },
        )

    /** The images and the place reports of a text chapter, kept while the screen is rebuilt. */
    internal val text = TextPages(screen, departing = { departing })

    /**
     * The destination named no page: the chapter opens where it was left (`READ-R1`). Taken before
     * any page is saved with the route.
     */
    val opensWhereLeft: Boolean = route.page == null

    /** What the frame shows. */
    val state: StateFlow<ReaderState> = screen.state

    /**
     * The pages of an image chapter: which of them have their files, and the zoom. They are kept
     * here while the screen is rebuilt, and go with the chapter.
     */
    internal val pages =
        ImagePages(
            loader =
                PageLoader(
                    viewModelScope,
                    load = { ScreenPage(screen, it).readSize() },
                    mayAskAgain = { ScreenPage(screen, it).mayAskAgain() },
                ),
            zoom = ImageZoom(),
            source = { ScreenPage(screen, it) },
        )

    /**
     * The reader values (#483): the theme, which every reader shares (`READ-C17`), and those of the
     * text reader and its sheets (#484). `null` until the first ones arrive, when the frame draws
     * the default theme. A change shows without reopening the chapter. A stream the core refuses
     * (its gate is closed) leaves them as they are.
     */
    val values: StateFlow<ReaderValues?> =
        core
            .preferences()
            .readerValues()
            .map<_, ReaderValues?> { it }
            .catch { refusal -> if (refusal !is ErrorCode) throw refusal }
            .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private var departing = false

    // The first page an object is told of is the one its chapter opened at, so that going back
    // from it is saved (#941). It is told once, by the ViewModel that made the object; the list
    // reports the moves after it.
    //
    // The page the chapter is shown at is saved with the route, the one the object moves it to as
    // well (#943): after process death the chapter opens there, and nothing moves it.
    init {
        viewModelScope.launch {
            var told = false
            state
                .filterIsInstance<ReaderState.Loaded>()
                .map { it.chapter }
                .filter { it.pages.isNotEmpty() }
                .distinctUntilChangedBy { it.startPage }
                .collect { chapter ->
                    if (!departing) savePage(chapter.startPage.toLong())
                    if (!told && chapter.contentType == ReaderContentType.IMAGE) {
                        // The object's page now: it may have moved since this state was made.
                        screen.command { it.screen.pageVisible(it.screen.currentPage()) }
                    }
                    told = true
                }
        }
    }

    /**
     * The user scrolled or zoomed the chapter: a position of another device moves the chapter no
     * more, also when the page on screen is still the same.
     */
    val scrolled: () -> Unit = {
        if (!departing) screen.command { it.screen.scrolled() }
    }

    /** Loads the chapter again: after "not ready", a failure, or in the offline state. */
    fun retry() = screen.command { it.screen.retry() }

    /** The writes of the sheets, and the failure they have to tell. */
    val writes = SettingWrites()

    /** Stores [change]. Taps are stored in their order, so each tap on a step button is one step. */
    fun change(change: ReadingChange) = command { writes.run(change.setting) { core.preferences().store(change) } }

    private val departure = MutableStateFlow<Departure?>(null)

    /** The neighbour to open now; the screen opens it and calls [left]. */
    val leaving: StateFlow<Departure?> = departure.asStateFlow()

    private var marking = false

    /**
     * The content shows [page]: it is reported to the object and saved with the route, so a rebuilt
     * screen opens there. From the moment a neighbour was asked for, until the screen is shown again,
     * nothing is reported: the pages that show while it leaves are not moves of the reader.
     */
    fun pageVisible(page: Int) {
        if (departing || page < 0) return
        savePage(page.toLong())
        screen.command { it.screen.pageVisible(page.toUInt()) }
    }

    /**
     * Next chapter: marks this one as finished (`READ-C29`) and only then opens the next. A save
     * that failed does not hold the reader back: Rust keeps it and tries it again.
     */
    fun next() {
        val chapter = leavable() ?: return
        val neighbour = chapter.next as? ReaderNeighbour.Available ?: return
        depart(chapter)
        marking = true
        screen.command {
            try {
                it.screen.markFinished()
            } catch (_: ErrorCode) {
                // Not stored, or the core refuses every command: the reader goes on either way.
            }
            leave(it.screen)
            marking = false
            departure.value = Departure(neighbour.chapterId)
        }
    }

    /** Previous chapter: it marks nothing. */
    fun previous() {
        val chapter = leavable() ?: return
        val neighbour = chapter.previous as? ReaderNeighbour.Available ?: return
        depart(chapter)
        screen.command { leave(it.screen) }
        departure.value = Departure(neighbour.chapterId)
    }

    /** The screen opened [leaving]. */
    fun left() {
        departure.value = null
        pages.zoom.reset()
    }

    /** The screen is shown, at first or again after Back: it takes taps and page reports again. */
    fun shown() {
        if (!marking && departure.value == null) departing = false
    }

    /** The open chapter, unless it is being left already. */
    private fun leavable(): ReaderChapter? = (state.value as? ReaderState.Loaded)?.chapter?.takeUnless { departing }

    private fun depart(chapter: ReaderChapter) {
        departing = true
        // The page is explicit from here: this chapter may be finished by now, and one that is
        // opened with no page starts at the top, not where it was left.
        if (chapter.pages.isNotEmpty()) savePage(route.page ?: chapter.startPage.toLong())
    }

    private fun savePage(page: Long) = replaceInputs(route.copy(page = page))
}

/** The page a route gives, never outside what the core takes; `null` is where the chapter was left. */
private fun ReaderRoute.firstPage(): UInt? = page?.coerceIn(0L, UInt.MAX_VALUE.toLong())?.toUInt()

/**
 * The reader object and its end. Closing a generated object only releases the handle, while the
 * session (its requests and downloads) ends with `finish`, so the ViewModel calls both. A core
 * that refuses `finish` has stopped every session already, and the handle is released all the same.
 */
internal class OpenReader(
    val screen: ReaderScreen,
) : AutoCloseable {
    override fun close() {
        try {
            screen.finish()
        } catch (_: ErrorCode) {
            // The gate refused: nothing is left to end.
        } finally {
            screen.close()
        }
    }
}
