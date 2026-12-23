package com.gatuno.designsystem.image

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos

// The blurhash format (https://github.com/woltapp/blurhash, "Algorithm"): one base-83 digit for
// the component counts, one for the largest AC value, four for the average colour and two per
// AC component.
private const val ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~"
private const val BASE = 83
private const val COUNTS_PER_AXIS = 9
private const val HEADER_DIGITS = 2
private const val DC_DIGITS = 4
private const val AC_DIGITS = 2
private const val AC_LEVELS = 19
private const val AC_ZERO = 9
private const val AC_QUANT_STEPS = 166.0
private const val CHANNEL_BITS = 8
private const val OPAQUE = 0xFF shl 24

/** The longest blurhash there is: the header, the average colour and nine by nine components. */
internal const val BLURHASH_MAX_LENGTH = DC_DIGITS + AC_DIGITS * COUNTS_PER_AXIS * COUNTS_PER_AXIS

/** The side, in pixels, a blurhash is decoded at; the picture has no detail to gain from more. */
internal const val BLURHASH_SIDE = 32

/** A decoded blurhash: [width] by [height] opaque ARGB pixels, row by row. */
internal class BlurhashPixels(
    val width: Int,
    val height: Int,
    val argb: IntArray,
)

/** One colour in linear light. */
private class Linear(
    val red: Double,
    val green: Double,
    val blue: Double,
)

/**
 * Decodes [hash] into a picture of [width] by [height] pixels, or answers null when [hash] is not
 * a blurhash: a character outside the alphabet, a header that announces more than nine components
 * on an axis, or a length that does not match its header.
 */
internal fun decodeBlurhash(
    hash: String,
    width: Int = BLURHASH_SIDE,
    height: Int = BLURHASH_SIDE,
): BlurhashPixels? {
    val digits = hash.map { ALPHABET.indexOf(it) }
    return if (wellFormed(digits)) picture(digits, width, height) else null
}

/** The component counts that the first digit of a hash announces. */
private class Counts(
    digit: Int,
) {
    val columns = digit % COUNTS_PER_AXIS + 1
    val rows = digit / COUNTS_PER_AXIS + 1
    val all = columns * rows
}

/** Whether [digits] are all of the alphabet and as many as their first one announces. */
private fun wellFormed(digits: List<Int>): Boolean =
    digits.size >= HEADER_DIGITS + DC_DIGITS &&
        digits.none { it < 0 } &&
        digits[0] < COUNTS_PER_AXIS * COUNTS_PER_AXIS &&
        digits.size == DC_DIGITS + AC_DIGITS * Counts(digits[0]).all

private fun picture(
    digits: List<Int>,
    width: Int,
    height: Int,
): BlurhashPixels {
    val counts = Counts(digits[0])
    val colours = colours(digits, counts.all)
    val acrossX = cosines(width, counts.columns)
    val acrossY = cosines(height, counts.rows)
    val argb =
        IntArray(width * height) { pixel ->
            colourAt(colours, acrossX[pixel % width], acrossY[pixel / width])
        }
    return BlurhashPixels(width, height, argb)
}

/** The number written in base 83 by [count] of [digits], starting at [from]. */
private fun number(
    digits: List<Int>,
    from: Int,
    count: Int,
): Int = (from until from + count).fold(0) { value, index -> value * BASE + digits[index] }

/** The average colour, then the AC components, in the order the hash lists them. */
private fun colours(
    digits: List<Int>,
    count: Int,
): List<Linear> {
    val largest = (digits[1] + 1) / AC_QUANT_STEPS
    val average = number(digits, HEADER_DIGITS, DC_DIGITS)
    val dc =
        Linear(
            toLinear(average shr (2 * CHANNEL_BITS)),
            toLinear(average shr CHANNEL_BITS and CHANNEL_MAX),
            toLinear(average and CHANNEL_MAX),
        )
    return listOf(dc) + (1 until count).map { ac(number(digits, DC_DIGITS + AC_DIGITS * it, AC_DIGITS), largest) }
}

private fun ac(
    value: Int,
    largest: Double,
): Linear =
    Linear(
        acChannel(value / (AC_LEVELS * AC_LEVELS), largest),
        acChannel(value / AC_LEVELS % AC_LEVELS, largest),
        acChannel(value % AC_LEVELS, largest),
    )

/** One quantised AC channel: the level is squared with its sign kept, then scaled. */
private fun acChannel(
    level: Int,
    largest: Double,
): Double {
    val signed = (level - AC_ZERO) / AC_ZERO.toDouble()
    return signed * abs(signed) * largest
}

/** `cos(pi * position * component / length)` for every position of one axis. */
private fun cosines(
    length: Int,
    components: Int,
): List<DoubleArray> = List(length) { position -> DoubleArray(components) { cos(PI * position * it / length) } }

/** The pixel whose basis values are [acrossX] and [acrossY], one per component of that axis. */
private fun colourAt(
    colours: List<Linear>,
    acrossX: DoubleArray,
    acrossY: DoubleArray,
): Int {
    var red = 0.0
    var green = 0.0
    var blue = 0.0
    for ((index, colour) in colours.withIndex()) {
        val basis = acrossX[index % acrossX.size] * acrossY[index / acrossX.size]
        red += colour.red * basis
        green += colour.green * basis
        blue += colour.blue * basis
    }
    return OPAQUE or (toSrgb(red) shl (2 * CHANNEL_BITS)) or (toSrgb(green) shl CHANNEL_BITS) or toSrgb(blue)
}
