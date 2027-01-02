package com.gatuno.designsystem.download

import android.icu.text.MeasureFormat
import android.icu.text.NumberFormat
import android.icu.util.Measure
import android.icu.util.MeasureUnit
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.platform.LocalConfiguration
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.designsystem.R
import java.util.Locale

private const val STEP = 1000.0

/** Why a download failed (`DOWN-C6`). Every reason has a text of its own. */
@get:StringRes
val BookDetailsDownloadFailure.message: Int
    get() =
        when (this) {
            BookDetailsDownloadFailure.SIGN_IN_AGAIN -> R.string.downloads_error_sign_in
            BookDetailsDownloadFailure.STORAGE_FULL -> R.string.downloads_error_storage_full
            BookDetailsDownloadFailure.NOT_FOUND -> R.string.downloads_error_not_found
            BookDetailsDownloadFailure.NO_ACCESS -> R.string.downloads_error_no_access
            BookDetailsDownloadFailure.TIMED_OUT -> R.string.downloads_error_timed_out
            BookDetailsDownloadFailure.SERVER -> R.string.downloads_error_server
            BookDetailsDownloadFailure.UNKNOWN -> R.string.downloads_error_unknown
        }

/** "34.2 MB", in the language of the app. */
@Composable
@ReadOnlyComposable
fun sizeText(bytes: ULong): String = sizeText(bytes, LocalConfiguration.current.locales[0])

fun sizeText(
    bytes: ULong,
    locale: Locale,
): String {
    val units = listOf(MeasureUnit.KILOBYTE, MeasureUnit.MEGABYTE, MeasureUnit.GIGABYTE)
    var size = bytes.toDouble() / STEP
    var unit = 0
    // 999.95 is written as 1000.0, which is 1 of the next unit.
    while (size >= STEP - ROUNDED_UP && unit < units.lastIndex) {
        size /= STEP
        unit++
    }
    val number = NumberFormat.getInstance(locale).apply { maximumFractionDigits = 1 }
    return MeasureFormat
        .getInstance(locale, MeasureFormat.FormatWidth.SHORT, number)
        .formatMeasures(Measure(size, units[unit]))
}

private const val ROUNDED_UP = 0.05
