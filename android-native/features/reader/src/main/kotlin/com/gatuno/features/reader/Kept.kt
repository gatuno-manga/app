package com.gatuno.features.reader

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver

/** What survives the screen being built again: where the reader was, in pages and not in pixels. */
internal data class Kept(
    val start: Int,
    val reported: Int,
    val moved: Boolean = false,
    val atTop: Boolean = true,
    val spot: Spot = Spot(start, 0f),
    val panCentre: Float = CENTRE,
    /** The height of the credits under the pages, so that a screen built again can be in them. */
    val tail: Int = 0,
)

/** Saves an [ImageReaderState] as its [Kept]. */
internal fun readerStateSaver(zoom: ImageZoom): Saver<ImageReaderState, Any> =
    listSaver<ImageReaderState, Any>(
        save = { saved(it.keep()) },
        restore = { ImageReaderState(LazyListState(), zoom, keptOf(it)) },
    )

private fun saved(kept: Kept): List<Any> =
    listOf(
        kept.start,
        kept.reported,
        kept.moved,
        kept.atTop,
        kept.spot.page,
        kept.spot.fraction,
        kept.tail,
        kept.panCentre,
    )

private fun keptOf(values: List<Any>): Kept {
    val (start, reported, moved) = values
    val (atTop, page, fraction) = values.drop(PLACE_FROM)
    return Kept(
        start = start as Int,
        reported = reported as Int,
        moved = moved as Boolean,
        atTop = atTop as Boolean,
        spot = Spot(page as Int, fraction as Float),
        panCentre = values.last() as Float,
        tail = values[TAIL_AT] as Int,
    )
}

private const val PLACE_FROM = 3
private const val TAIL_AT = 6

/** The scroll of [next] that puts a screen built again where it was, in a chapter that opened at [start]. */
internal fun Kept.scrollIn(
    next: PageColumn,
    start: Int,
): Int =
    when {
        !moved -> next.top(start)
        atTop -> 0
        else -> next.yOf(spot) - next.viewport / 2
    }
