package com.gatuno.features.reader

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue

/** The zoom is between 50% and 400% of the column (`READ-C7`). */
internal const val MIN_ZOOM = 0.5f
internal const val MAX_ZOOM = 4f

/**
 * The zoom of the image reader of one opened chapter: it is there after a rotation, and 100% again
 * once a neighbour was opened (`READ-C8`).
 */
internal class ImageZoom {
    var value by mutableFloatStateOf(1f)
        private set

    fun set(zoom: Float) {
        value = zoom.coerceIn(MIN_ZOOM, MAX_ZOOM)
    }

    fun reset() = set(1f)
}
