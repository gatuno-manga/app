package com.gatuno.designsystem.image

import kotlin.math.pow

// The sRGB transfer function (IEC 61966-2-1).
private const val SRGB_LINEAR_LIMIT = 0.04045
private const val LINEAR_SRGB_LIMIT = 0.0031308
private const val SRGB_SLOPE = 12.92
private const val SRGB_OFFSET = 0.055
private const val SRGB_GAMMA = 2.4
private const val ROUND_UP = 0.5

/** The largest value of an 8-bit channel. */
internal const val CHANNEL_MAX = 255

/** The linear light of an sRGB [channel] of 0 to 255. */
internal fun toLinear(channel: Int): Double {
    val value = channel / CHANNEL_MAX.toDouble()
    val gamma = value > SRGB_LINEAR_LIMIT
    return if (gamma) ((value + SRGB_OFFSET) / (1 + SRGB_OFFSET)).pow(SRGB_GAMMA) else value / SRGB_SLOPE
}

/** The sRGB channel, 0 to 255, of a [linear] light; out-of-range light is clamped. */
internal fun toSrgb(linear: Double): Int {
    val value = linear.coerceIn(0.0, 1.0)
    val gamma = value > LINEAR_SRGB_LIMIT
    val encoded = if (gamma) (1 + SRGB_OFFSET) * value.pow(1 / SRGB_GAMMA) - SRGB_OFFSET else value * SRGB_SLOPE
    return (encoded * CHANNEL_MAX + ROUND_UP).toInt()
}
