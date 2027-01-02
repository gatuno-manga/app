package com.gatuno.designsystem.book

/**
 * The number of a chapter as the app writes it: a whole number without decimals, and any other as
 * it is, so chapter 10.5 is between 10 and 11.
 */
fun chapterNumberText(number: Double): String {
    val whole = number.toLong()
    return if (number == whole.toDouble()) whole.toString() else number.toString()
}
