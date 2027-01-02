package com.gatuno.features.reader

import kotlin.math.roundToInt

/** The places of the list as it is on the screen, and the way back to the one that is kept. */
internal class KeptScreen(
    private val view: PlaceView,
    private val inputs: () -> Inputs,
) {
    private val list = view.list

    /** Tells the places at the top and at the bottom of the screen. */
    fun report(moved: Moved) {
        val screen = screen()
        val info = list.layoutInfo
        val first = screen.at(info.viewportStartOffset) ?: return
        val last = screen.until(info.viewportEndOffset) ?: return
        inputs().report(first, last, moved)
    }

    /** What is kept of the screen as it is: its start, or the paragraph in its middle. */
    fun middle(): Anchor {
        if (!list.canScrollBackward) return Anchor(Hold.Start, TextSpot.TOP)
        val info = list.layoutInfo
        val spot = screen().at((info.viewportStartOffset + info.viewportEndOffset) / 2)
        return spot?.let { Anchor(Hold.Middle, it) } ?: view.anchor.value
    }

    /**
     * Whether the whole text is on the screen from its start. What is drawn under the text is not
     * asked about: the end of the text is where its last piece ends.
     */
    fun fits(): Boolean {
        if (list.canScrollBackward) return false
        val info = list.layoutInfo
        val last = info.visibleItemsInfo.firstOrNull { it.index == view.map.pieces.lastIndex + TITLE_ITEMS }
        return last != null && last.offset + last.size <= info.viewportEndOffset - info.afterContentPadding
    }

    /** Puts the kept place back where it was. */
    suspend fun restore() {
        val kept = view.anchor.value
        if (kept.hold == Hold.Start) {
            list.scrollToItem(0)
            return
        }
        val at = view.map.locate(kept.spot)
        val index = at.piece + TITLE_ITEMS
        // The height of the item is known only once it is on the screen. One that is there is not
        // moved away first, which would drop what is above it and draw it anew.
        if (sizeOf(index) == null) list.scrollToItem(index)
        val size = sizeOf(index) ?: return
        val info = list.layoutInfo
        val edge =
            if (kept.hold == Hold.Top) {
                info.viewportStartOffset
            } else {
                (info.viewportStartOffset + info.viewportEndOffset) / 2
            }
        val room = inputs().gap(index)
        list.scrollToItem(index, room + (at.fraction * (size - room)).roundToInt() - edge)
    }

    private fun sizeOf(index: Int): Int? =
        list.layoutInfo.visibleItemsInfo
            .firstOrNull { it.index == index }
            ?.size

    private fun screen() =
        TextScreen(
            view.map,
            list.layoutInfo.visibleItemsInfo.map { ItemBox(it.index, it.offset, it.size) },
            inputs().gap,
        )
}
