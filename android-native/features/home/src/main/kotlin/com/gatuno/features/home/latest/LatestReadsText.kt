package com.gatuno.features.home.latest

import android.text.format.DateFormat
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.LatestRead
import com.gatuno.core.ffi.LatestReadPlace
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.features.home.R
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Date

/** "Today", "Yesterday" or the date of [epochDay], as the language of the app writes it. */
@Composable
internal fun dayText(
    epochDay: Long,
    today: Long,
): String =
    when (epochDay) {
        today -> stringResource(R.string.home_latest_reads_today)
        today - 1 -> stringResource(R.string.home_latest_reads_yesterday)
        else ->
            DateTimeFormatter
                .ofLocalizedDate(FormatStyle.LONG)
                .withLocale(LocalConfiguration.current.locales[0])
                .format(LocalDate.ofEpochDay(epochDay))
    }

/** The chapter and where it was left: "Chapter 118 · Page 12". With no number, the place alone. */
@Composable
internal fun LatestRead.chapterText(): String {
    val chapter = number?.let { chapterNumberText(it) }
    return when (val left = place) {
        is LatestReadPlace.Page -> {
            val page = left.number.toInt()
            chapter?.let { stringResource(R.string.home_latest_reads_chapter_page, it, page) }
                ?: stringResource(R.string.home_latest_reads_page, page)
        }
        LatestReadPlace.Completed ->
            chapter?.let { stringResource(R.string.home_latest_reads_chapter_completed, it) }
                ?: stringResource(R.string.home_latest_reads_completed)
    }
}

/** The time of the day, by the clock of the device, and how many more chapters of the book it had. */
@Composable
internal fun LatestRead.whenText(): String {
    val time = DateFormat.getTimeFormat(LocalContext.current).format(Date(readAtMillis))
    val more = others.toInt()
    return if (more == 0) time else pluralStringResource(R.plurals.home_latest_reads_more, more, time, more)
}
