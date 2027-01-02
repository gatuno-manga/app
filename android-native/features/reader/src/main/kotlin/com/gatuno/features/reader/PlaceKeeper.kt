package com.gatuno.features.reader

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.unit.IntSize
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/** At most five reports a second while the user scrolls (`READ-C30`). */
internal const val REPORT_EVERY_MILLIS = 200L

/** What of the screen a change of layout keeps where it is. */
internal enum class Hold {
    /** The start of the chapter, with its title. */
    Start,

    /** The place the chapter opened at, at the top, until it was shown there. */
    Top,

    /** The paragraph in the middle of the screen (`READ-C33`). */
    Middle,
}

/** The place that is kept. It is saved, so it outlives a turn of the screen. */
@Immutable
internal data class Anchor(
    val hold: Hold,
    val spot: TextSpot,
) {
    companion object {
        /** The one a chapter opens with, at the place its state gives. */
        fun opening(spot: TextSpot) = Anchor(if (spot == TextSpot.TOP) Hold.Start else Hold.Top, spot)

        val Saver =
            listSaver<Anchor, Any>(
                save = { listOf(it.hold.name, it.spot.block, it.spot.fraction) },
                restore = { Anchor(Hold.valueOf(it[0] as String), TextSpot(it[1] as Int, it[2] as Double)) },
            )
    }
}

/** What made a report. */
internal enum class Moved {
    /** The chapter was shown at the place it opens at. */
    Placed,

    /** The user scrolled. */
    Scrolled,
}

/**
 * What the keeper needs of the screen as it is now: the room above the text of the item of an
 * index, in pixels, whether that item is an image that is not there yet, what takes a report, and
 * what is told at once that the user scrolls.
 */
internal data class Inputs(
    /** What the items are drawn with. A change of it lays the text out again. */
    val look: TextLook,
    /** The place the chapter opens at. A change of it is the object moving the chapter (#943). */
    val start: TextSpot,
    val gap: (Int) -> Int,
    val pending: (Int) -> Boolean,
    val report: (first: TextSpot, last: TextSpot, moved: Moved) -> Unit,
    val scrolled: () -> Unit = {},
)

/** The list of one text and the place that is kept in it. */
internal data class PlaceView(
    val list: LazyListState,
    val map: TextMap,
    val anchor: MutableState<Anchor>,
)

/**
 * The object moved the chapter (#943): it is shown at [start] and told there once more, as it was
 * when it opened. A screen built again keeps the place it had.
 */
private fun PlaceView.moveTo(
    start: TextSpot,
    pages: TextPages,
) {
    val before = pages.openedAt
    pages.openedAt = start
    if (before == null || before == start) return
    anchor.value = Anchor.opening(start)
    pages.placed = false
    pages.wholeTold = false
}

private data class Sample(
    val scrolling: Boolean,
    val position: Pair<Int, Int>,
    val look: TextLook,
    val start: TextSpot,
    val viewport: IntSize,
    val sizes: Map<Int, Int>,
    val pending: Boolean,
)

/** A scroll of the user that runs: where it began, and what reports it meanwhile. */
private class Scroll(
    val from: Pair<Int, Int>,
    val ticker: Job,
) {
    /** It was away from [from]: it counts also when it comes back there. */
    var moved = false
}

/**
 * Keeps the place of a text chapter and reports it. The list is put at the place the chapter opens
 * at, and put back at the kept place each time the text is laid out again: a change of a value, a
 * turn of the screen, an image that gets its size. Those report nothing. A scroll of the user moves
 * the kept place and is reported, at most five times a second and once when it ends (#1010). The
 * first time the text is there at the place it opens at, that is reported once: it is where the
 * chapter was put, which the object takes for no move.
 *
 * One more report is no move either: a text that a new layout brought whole onto the screen cannot
 * be scrolled, so that is the only way its end is ever told. The object counts it as read.
 */
internal class PlaceKeeper(
    private val view: PlaceView,
    private val pages: TextPages,
    private val inputs: () -> Inputs,
) {
    private val list = view.list
    private val screen = KeptScreen(view, inputs)
    private var scroll: Scroll? = null
    private var previous: Sample? = null

    suspend fun keep() =
        coroutineScope {
            snapshotFlow(::sample).collect { take(it) }
        }

    private fun sample(): Sample {
        val now = inputs()
        val items = list.layoutInfo.visibleItemsInfo
        return Sample(
            scrolling = list.isScrollInProgress,
            position = position,
            look = now.look,
            start = now.start,
            viewport = list.layoutInfo.viewportSize,
            sizes = items.associate { it.index to it.size },
            pending = items.any { now.pending(it.index) },
        )
    }

    private val position: Pair<Int, Int>
        get() = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset

    private suspend fun CoroutineScope.take(sample: Sample) {
        // Nothing is measured yet, or there is no text to keep a place in.
        if (sample.sizes.isEmpty() || view.map.isEmpty) return
        view.moveTo(sample.start, pages)
        val running = scroll
        when {
            sample.scrolling -> follow(running ?: begin())
            running != null -> end(running)
            relaid(previous, sample) -> screen.restore()
        }
        val now = sample()
        previous = now
        if (sample.scrolling || now.pending) return
        place()
        whole()
    }

    /** The user asked for the start of the chapter: that is a move, told as a scroll is. */
    suspend fun toStart() {
        // A text that was not placed yet is first: the move would pass for where it was put.
        place()
        scroll?.ticker?.cancel()
        scroll = null
        inputs().scrolled()
        list.scrollToItem(0)
        view.anchor.value = Anchor(Hold.Start, TextSpot.TOP)
        screen.report(Moved.Scrolled)
    }

    /** The screen goes while a scroll runs: what it came to is told now or never. */
    fun leave() {
        scroll?.let(::end)
    }

    private fun CoroutineScope.begin(): Scroll {
        // A scroll before the text was placed: where it began is where the chapter was put.
        place()
        // Said at once and not with the first report: nothing is to move the chapter under the
        // finger (#943).
        inputs().scrolled()
        val from = previous?.position ?: position
        var reported = from
        val ticker =
            launch {
                while (isActive) {
                    delay(REPORT_EVERY_MILLIS)
                    val at = position
                    if (at != reported) {
                        reported = at
                        screen.report(Moved.Scrolled)
                    }
                }
            }
        return Scroll(from, ticker).also { scroll = it }
    }

    private fun follow(running: Scroll) {
        if (position != running.from) running.moved = true
        if (running.moved) view.anchor.value = screen.middle()
    }

    private fun end(running: Scroll) {
        running.ticker.cancel()
        scroll = null
        if (!running.moved && position == running.from) return
        view.anchor.value = screen.middle()
        screen.report(Moved.Scrolled)
    }

    private fun place() {
        if (pages.placed) return
        pages.placed = true
        pages.wholeTold = screen.fits()
        screen.report(Moved.Placed)
        if (view.anchor.value.hold == Hold.Top) view.anchor.value = screen.middle()
    }

    private fun whole() {
        if (pages.wholeTold || !screen.fits()) return
        pages.wholeTold = true
        screen.report(Moved.Placed)
    }
}

private fun relaid(
    before: Sample?,
    now: Sample,
): Boolean =
    before == null ||
        before.look != now.look ||
        before.start != now.start ||
        before.viewport != now.viewport ||
        now.sizes.any { (index, size) -> before.sizes[index]?.let { it != size } == true }
