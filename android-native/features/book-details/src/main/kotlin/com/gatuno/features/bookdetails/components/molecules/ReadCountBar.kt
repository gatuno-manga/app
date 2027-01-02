package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsReadCount
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.R

private val BarHeight = 4.dp

/** The bar and what is filled of it, for tests: neither says anything. */
internal object ReadCountTags {
    const val BAR = "read-count-bar"
    const val FILLED = "read-count-filled"
}

/** "117 of 120 read", or "read in [language]", under the bar of how much that is (`BOOK-C23`), said as one sentence. */
@Composable
internal fun ReadCountBar(
    count: BookDetailsReadCount,
    modifier: Modifier = Modifier,
    language: String? = null,
) {
    val read = count.read.toInt()
    val total = count.total.toInt()
    val (shown, spoken) = countTexts(read, total, language)
    Column(
        modifier.clearAndSetSemantics { contentDescription = spoken },
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Bar(if (total > 0) read.toFloat() / total else 0f)
        Text(
            text = shown,
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
            textAlign = TextAlign.Center,
        )
    }
}

/** What is drawn and what a screen reader hears of [read] of [total], of [language] when it is named. */
@Composable
private fun countTexts(
    read: Int,
    total: Int,
    language: String?,
): Pair<String, String> =
    if (language == null) {
        pluralStringResource(R.plurals.book_details_read_count, total, total, read) to
            pluralStringResource(R.plurals.book_details_read_count_spoken, total, total, read)
    } else {
        pluralStringResource(R.plurals.book_details_read_count_in, total, total, read, language) to
            pluralStringResource(R.plurals.book_details_read_count_in_spoken, total, total, read, language)
    }

@Composable
private fun Bar(
    share: Float,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier
            .fillMaxWidth()
            .height(BarHeight)
            .clip(CircleShape)
            .background(MaterialTheme.colorScheme.outline)
            .testTag(ReadCountTags.BAR),
    ) {
        Box(
            Modifier
                .fillMaxHeight()
                .fillMaxWidth(share)
                .background(MaterialTheme.colorScheme.primary)
                .testTag(ReadCountTags.FILLED),
        )
    }
}
