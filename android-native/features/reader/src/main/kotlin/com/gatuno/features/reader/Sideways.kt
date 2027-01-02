package com.gatuno.features.reader

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue

/** The middle of the page in the middle of the screen. */
internal const val CENTRE = 0.5f

/**
 * Where the pages are from side to side: [centre] is the point of a page, as a part of its width,
 * that is in the middle of the screen. It means the same at every zoom and width of the screen.
 */
internal class Sideways(
    centre: Float,
) {
    var centre by mutableFloatStateOf(centre)
        private set

    /** The width of the screen in pixels. */
    var screen = 0

    /** Where the left edge of a page [width] wide is on the screen. */
    fun xOf(width: Int): Float {
        if (width <= screen) return (screen - width) / 2f
        return -(centre * width - screen / 2f).coerceIn(0f, (width - screen).toFloat())
    }

    /** Moves pages [width] wide [by] pixels to the side; answers how much of it they moved. */
    fun pan(
        width: Int,
        by: Float,
    ): Float {
        var moved = 0f
        if (width > screen) {
            val old = -xOf(width)
            val new = (old - by).coerceIn(0f, (width - screen).toFloat())
            centre = (new + screen / 2f) / width
            moved = old - new
        }
        return moved
    }

    /** The point of a page [width] wide that is at [x] on the screen, as a part of its width. */
    fun across(
        x: Float,
        width: Int,
    ): Float = (x - xOf(width)) / width

    /** Puts the point [across] of a page [width] wide at [x] of a screen [screen] wide. */
    fun put(
        across: Float,
        x: Float,
        width: Int,
    ) {
        val left = x - across * width
        centre = if (width > screen) (screen / 2 - left) / width else CENTRE
    }
}
