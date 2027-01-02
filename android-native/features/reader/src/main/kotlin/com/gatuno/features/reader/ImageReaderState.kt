package com.gatuno.features.reader

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.geometry.Offset
import kotlin.math.roundToInt

/** What the screen is when a column is laid out: the page the chapter opens at, and widths in pixels. */
internal data class ReaderView(
    val opening: Int,
    val screen: Int,
    val base: Int,
)

/** The point of the chapter that fingers hold while they zoom: a [spot] down, and [across] a page. */
internal data class Held(
    val spot: Spot,
    val across: Float,
)

/** A zoom around fingers that hold [held] and are at [at] on the screen. */
private data class Focal(
    val held: Held,
    val at: Offset,
)

/**
 * Where the image reader is. The list under it counts pixels, which mean something else after a
 * page got its size, the screen turned or the zoom changed, so each [lay] of a new column puts the
 * list back at the same point of the same page:
 *
 * - until the user moved, the top of the page the chapter opened at;
 * - at the top of the chapter, the top;
 * - otherwise the point in the middle of the screen, or under the fingers while they zoom.
 *
 * It also says which page the reader is on ([observe]): only the user moving changes it.
 */
internal class ImageReaderState(
    val list: LazyListState,
    private val zoom: ImageZoom,
    private val kept: Kept,
) {
    var column: PageColumn? = null
        private set
    private var columnWidth = 0

    /** The fling of the list, which a new column does not stop. */
    val fling = KeptFling()

    /** Where the pages are from side to side. */
    val sideways = Sideways(kept.panCentre)

    /**
     * [column] for the measure of the items. A list can measure an item with what it composed for it
     * before the column changed, and an offset that is past that old height moves the list on; so the
     * items ask here for their size while they are measured.
     */
    var measured by mutableStateOf<PageColumn?>(null)
        private set

    /** Counts the columns laid out, so that what watches the scroll sees each of them. */
    var version by mutableIntStateOf(0)
        private set

    /** The height of the credits under the pages, as it was measured; 0 until it was. */
    var tail by mutableIntStateOf(kept.tail)

    /** Whether a drag or a fling moves zoomed pages, which the list is not told of. */
    var panning: () -> Boolean = { false }

    private var focal: Focal? = null
    private var seen: Int? = null
    private var movedUnseen = false
    private var moved = kept.moved
    private var moveTold = false

    private var reported = kept.reported
    private var start = kept.start

    /** How far the list is scrolled, as [column] counts. */
    private fun scroll(of: PageColumn): Int =
        Snapshot.withoutReadObservation {
            of.scrollOf(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
        }

    /** Puts the list at the same place of [next] as it was at in the column before. */
    fun lay(
        next: PageColumn,
        view: ReaderView,
    ) {
        val old = column
        // The first column of a screen that was built again is no move of the reader object: the
        // page it opens at is the one that was saved, and the place inside it is kept here.
        if (old == null) start = view.opening
        val jumps = view.opening != start
        if (old === next && !jumps && view.screen == sideways.screen) return
        val scrolled = old?.let { scroll(it) }
        // A scroll that was not looked at yet is the user's, and it is not lost with the old column.
        if (scrolled != null && seen != null && scrolled != seen) {
            movedUnseen = true
            moved = true
        }
        if (jumps) jumpTo(view.opening)
        val zoomed = focal.takeIf { !jumps }
        focal = null
        val target = targetOf(Relay(old, next, scrolled ?: 0, view.screen), zoomed).coerceIn(0, next.maxScroll)
        column = next
        measured = next
        columnWidth = view.base
        sideways.screen = view.screen
        list.place(next, target, fling)
        seen = target
        movedUnseen = movedUnseen || zoomed != null
        // Read and written here, in a composition, which the count must not start again.
        Snapshot.withoutReadObservation { version++ }
    }

    /** The scroll of the new column of [relay] that keeps what the user was looking at. */
    private fun targetOf(
        relay: Relay,
        zoomed: Focal?,
    ): Int {
        val (old, next, scrolled) = relay
        return when {
            old == null -> kept.scrollIn(next, start)
            zoomed != null -> {
                sideways.screen = relay.screen
                sideways.put(zoomed.held.across, zoomed.at.x, next.width)
                next.yOf(zoomed.held.spot) - zoomed.at.y.roundToInt()
            }
            !moved -> next.top(start)
            scrolled == 0 -> 0
            else -> next.yOf(old.spotAt(scrolled + old.viewport / 2)) - next.viewport / 2
        }
    }

    /** The reader object moved the chapter it opened: it is shown there, and that is no move. */
    private fun jumpTo(page: Int) {
        start = page
        reported = page
        moved = false
        movedUnseen = false
    }

    /** What is under [at], to be kept there through the zooms that follow. */
    fun hold(at: Offset): Held? =
        column?.let { Held(it.spotAt(scroll(it) + at.y.roundToInt()), sideways.across(at.x, it.width)) }

    /** Sets the zoom to [value], with [held] under the fingers at [at]. */
    fun zoomTo(
        value: Float,
        held: Held,
        at: Offset,
    ) {
        val old = column ?: return
        zoom.set(value)
        if ((columnWidth * zoom.value).roundToInt() != old.width) {
            focal = Focal(held, at)
        } else {
            sideways.put(held.across, at.x, old.width)
            list.dispatchRawDelta(old.yOf(held.spot) - at.y - scroll(old))
        }
    }

    /**
     * Looks at where the list is. Answers the page to report, when the user moved to another one,
     * or when the end of the chapter was on the screen as it opened: never for a change of size.
     * [shownAll] says whether the pages on the screen have their files. [onFirstMove] is called
     * once, when the user first moved or zoomed the pages, also by a scroll that stays on its page.
     */
    fun observe(
        onFirstMove: () -> Unit = {},
        shownAll: (PageColumn, Int) -> Boolean,
    ): Int? {
        val page = column?.let { pageNow(it, shownAll) }?.takeIf { it != reported }
        // Said before the page, so that a scroll that stays on its page is told too.
        if (moved && !moveTold) {
            moveTold = true
            onFirstMove()
        }
        if (page != null) reported = page
        return page
    }

    private fun pageNow(
        at: PageColumn,
        shownAll: (PageColumn, Int) -> Boolean,
    ): Int? {
        val scrolled = scroll(at)
        val user = movedUnseen || (seen != null && scrolled != seen)
        movedUnseen = false
        seen = scrolled
        if (user) moved = true
        return when {
            user -> at.currentPage(scrolled)
            !moved && at.endShown(scrolled) && shownAll(at, scrolled) -> at.pages - 1
            else -> null
        }
    }

    /**
     * Puts the list at the start because the user asked for it. The page to report is the first one,
     * whichever crosses the middle there, so nothing more is told until the user moves again.
     */
    fun toStart() {
        focal = null
        movedUnseen = false
        moved = true
        reported = 0
        seen = 0
        fling.takeCut()
        list.requestScrollToItem(0)
    }

    /** What to keep of it while the screen is not there. */
    fun keep(): Kept {
        val at = column ?: return kept
        val scrolled = scroll(at)
        return Kept(
            start = start,
            reported = reported,
            moved = moved || (seen != null && scrolled != seen),
            atTop = scrolled == 0,
            spot = at.spotAt(scrolled + at.viewport / 2),
            panCentre = sideways.centre,
            tail = tail,
        )
    }
}

/**
 * Asks the list for [target] only when it is not there by itself: asking stops a fling, and a list
 * keeps its first item by its key.
 */
private fun LazyListState.place(
    next: PageColumn,
    target: Int,
    fling: KeptFling,
) {
    val (index, offset) = next.position(target)
    val there =
        Snapshot.withoutReadObservation {
            val first = firstVisibleItemIndex
            val key = next.parts.getOrNull(first)?.key ?: END_KEY
            val shown = layoutInfo.visibleItemsInfo.any { it.index == first && it.key == key }
            shown && next.scrollOf(first, firstVisibleItemScrollOffset) == target
        }
    if (!there) {
        fling.noteCut()
        requestScrollToItem(index, offset)
    }
}

/** A column that takes the place of another, on a screen [screen] wide. */
private data class Relay(
    val old: PageColumn?,
    val next: PageColumn,
    val scrolled: Int,
    val screen: Int,
)
