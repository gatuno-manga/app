package com.gatuno.features.reader

/**
 * The pixels of one item of the page list, and of the screen. The item starts [pageTop] pixels into
 * its page, which is [pageHeight] tall.
 */
internal data class PartSize(
    val width: Int,
    val height: Int,
    val viewport: Int,
    val pageTop: Int,
    val pageHeight: Int,
)
