package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.CardReading
import com.gatuno.designsystem.R
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.theme.GatunoSpacing

/** How tall the bar inside a cover is. */
internal val ReadingBarHeight = 4.dp

private const val LINE_ALPHA = 0.72f
private const val LINE_LINES = 2

/** What a card shows: "Ch. 42 of 120", "Ch. 42" or "Completed". */
@Composable
internal fun CardReading.shown(): String =
    when (this) {
        is CardReading.Finished -> stringResource(R.string.book_reading_finished)
        is CardReading.Chapter ->
            total?.let {
                stringResource(R.string.book_reading_chapter_of, chapterNumberText(number), it.toInt())
            } ?: stringResource(R.string.book_reading_chapter, chapterNumberText(number))
    }

/** What a screen reader says of it: as [shown], with no abbreviation. */
@Composable
internal fun CardReading.spoken(): String =
    when (this) {
        is CardReading.Finished -> stringResource(R.string.book_reading_finished)
        is CardReading.Chapter ->
            total?.let {
                stringResource(R.string.book_reading_spoken_chapter_of, chapterNumberText(number), it.toInt())
            } ?: stringResource(R.string.book_reading_spoken_chapter, chapterNumberText(number))
    }

/** How much of the bar is filled: the chapter over the total; no bar when there is no total. */
private val CardReading.share: Float?
    get() =
        when (this) {
            is CardReading.Finished -> 1f
            is CardReading.Chapter ->
                total?.takeIf { it > 0u }?.let { (number / it.toDouble()).toFloat().coerceIn(0f, 1f) }
        }

/** The line of a card under, or over, its cover. */
@Composable
internal fun ReadingLine(
    reading: CardReading,
    modifier: Modifier = Modifier,
) {
    Text(
        text = reading.shown(),
        modifier = modifier,
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurface.copy(alpha = LINE_ALPHA),
        maxLines = LINE_LINES,
        overflow = TextOverflow.Ellipsis,
    )
}

/** The bar at the bottom of a cover, on a track of the ground so it reads on any picture. */
@Composable
internal fun ReadingBar(
    reading: CardReading?,
    modifier: Modifier = Modifier,
) {
    val share = reading?.share ?: return
    Box(
        modifier
            .fillMaxWidth()
            .padding(GatunoSpacing.sm)
            .height(ReadingBarHeight)
            .clip(CircleShape)
            .background(MaterialTheme.colorScheme.background)
            .testTag(BookReadingTestTags.BAR),
    ) {
        Box(
            Modifier
                .fillMaxHeight()
                .fillMaxWidth(share)
                .background(MaterialTheme.colorScheme.primary)
                .testTag(BookReadingTestTags.FILLED),
        )
    }
}
