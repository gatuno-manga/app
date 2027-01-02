package com.gatuno.features.reader

import com.gatuno.designsystem.image.PageRows
import kotlin.math.abs
import kotlin.math.roundToInt

/** The width and height of a page, as the ratio it is drawn with. */
internal data class PageRatio(
    val width: Int,
    val height: Int,
)

private const val FALLBACK_WIDTH = 7
private const val FALLBACK_HEIGHT = 10

/** The ratio of a page nothing is known of (`READ-C6`). */
internal val FallbackRatio = PageRatio(FALLBACK_WIDTH, FALLBACK_HEIGHT)

/** What the column needs of one page to lay it out. */
internal data class PageShape(
    val ratio: PageRatio,
    /** The parts it is drawn in; empty for a page that is not there yet. */
    val rows: List<PageRows> = emptyList(),
    /** The least height of the page in pixels, for one that shows a message. */
    val minHeight: Int = 0,
)

/** One part of a page in the list: [height] pixels tall, starting [top] pixels into the chapter. */
internal data class Part(
    val page: Int,
    val part: Int,
    val top: Int,
    val height: Int,
) {
    val key: String get() = if (part == 0) "$page" else "$page:$part"
}

/** A point of a chapter that does not move when pages change their size: a page, and how far in it. */
internal data class Spot(
    val page: Int,
    val fraction: Float,
)

/** The pages within this many screens of the ones shown are loaded (`READ-C34`). */
private const val SCREENS_AROUND = 2

/**
 * The chapter as one column of pages, in pixels, for a screen [viewport] tall and pages
 * [width] wide. It is pure: every question of where something is, and of which page that is, is
 * answered from it. Under the last page is a [tail] of that height, the credits: it can be scrolled
 * to and is no page, so [total] and the pages do not count it.
 */
internal class PageColumn(
    shapes: List<PageShape>,
    val width: Int,
    val viewport: Int,
) {
    private val tops = IntArray(shapes.size + 1)
    val parts: List<Part>

    init {
        val all = ArrayList<Part>(shapes.size)
        shapes.forEachIndexed { page, shape ->
            val ratio = shape.ratio
            val scaled = (width.toDouble() * ratio.height / ratio.width).roundToInt()
            val height = maxOf(scaled, shape.minHeight, 1)
            tops[page + 1] = tops[page] + height
            all += partsOf(page, height, shape.rows)
        }
        parts = all
    }

    private fun partsOf(
        page: Int,
        height: Int,
        rows: List<PageRows>,
    ): List<Part> {
        if (rows.size <= 1) return listOf(Part(page, 0, tops[page], height))
        val source = rows.last().lines.last + 1

        // Each edge is rounded from the top of the page, so the parts leave no gap between them.
        fun edge(row: Int) = (height.toDouble() * row / source).roundToInt()
        return rows.mapIndexed { index, each ->
            Part(page, index, tops[page] + edge(each.lines.first), edge(each.lines.last + 1) - edge(each.lines.first))
        }
    }

    /** The height of what is under the last page; 0 with nothing there. */
    var tail = 0
        private set

    /** This column with a tail [height] pixels tall, which is given once, as it is built. */
    fun over(height: Int): PageColumn = apply { tail = height }

    val pages: Int get() = tops.size - 1
    val total: Int get() = tops.last()
    val maxScroll: Int get() = maxOf(0, total + tail - viewport)

    fun top(page: Int): Int = tops[page.coerceIn(0, pages - 1)]

    fun height(page: Int): Int = tops[page.coerceIn(0, pages - 1) + 1] - top(page)

    /** The page that holds the point [y]. */
    fun pageAt(y: Int): Int {
        val found = tops.binarySearch(y.coerceIn(0, maxOf(0, total - 1)))
        // Not a top: the point is inside the page before the one it would be inserted at.
        return (if (found >= 0) found else -found - 2).coerceIn(0, pages - 1)
    }

    /** A point in the tail is a spot of the page after the last one, which does not scale with them. */
    fun spotAt(y: Int): Spot {
        if (tail > 0 && y >= total) return Spot(pages, (y - total).toFloat() / tail)
        val page = pageAt(y)
        return Spot(page, (y - top(page)).toFloat() / height(page))
    }

    fun yOf(spot: Spot): Int =
        if (spot.page >= pages) {
            total + (spot.fraction * tail).roundToInt()
        } else {
            top(spot.page) + (spot.fraction * height(spot.page)).roundToInt()
        }

    /** The index of the part at [scroll], and how far into it that is; the tail is after the parts. */
    fun position(scroll: Int): Pair<Int, Int> {
        if (tail > 0 && scroll >= total) return parts.size to scroll - total
        var low = 0
        var high = parts.lastIndex
        while (low < high) {
            val middle = (low + high + 1) / 2
            if (parts[middle].top <= scroll) low = middle else high = middle - 1
        }
        return low to scroll - parts[low].top
    }

    /** The scroll of the part [index] scrolled [offset] pixels. */
    fun scrollOf(
        index: Int,
        offset: Int,
    ): Int = (if (index >= parts.size) total else parts[index.coerceAtLeast(0)].top) + offset
}

/** Whether the end of the last page is on the screen when it is scrolled to [scroll]. */
internal fun PageColumn.endShown(scroll: Int): Boolean = scroll + viewport >= total

/**
 * The current page at [scroll]: the one that crosses the middle of the screen, or the last one
 * once its end is on the screen, which a short one would never get to the middle (`READ-C33`).
 */
internal fun PageColumn.currentPage(scroll: Int): Int =
    if (endShown(scroll)) {
        pages - 1
    } else {
        pageAt(
            scroll + viewport / 2,
        )
    }

/**
 * The pages within about two screens of what [scroll] shows, in both directions, the nearest to
 * the middle of the screen first.
 */
internal fun PageColumn.around(scroll: Int): List<Int> {
    val reach = viewport * SCREENS_AROUND
    val first = pageAt(scroll - reach)
    val last = pageAt(scroll + viewport + reach - 1)
    val middle = pageAt(scroll + viewport / 2)
    return (first..last).sortedBy { abs(it - middle) }
}
