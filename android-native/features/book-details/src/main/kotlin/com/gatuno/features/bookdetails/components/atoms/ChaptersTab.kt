package com.gatuno.features.bookdetails.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.R

private val RowHeight = 48.dp
private val IndicatorHeight = 3.dp
private val IndicatorShape = RoundedCornerShape(2.dp)
private val TextPadding = 10.dp

/**
 * `Core/Atom/Livro/Aba`, over the line of its row. The app has this one tab, so there is nothing to
 * choose: it is the heading of the chapters.
 */
@Composable
internal fun ChaptersTab(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().heightIn(min = RowHeight), contentAlignment = Alignment.BottomStart) {
        HorizontalDivider(color = LocalGatunoColors.current.divider)
        Column(Modifier.width(IntrinsicSize.Max)) {
            Text(
                text = stringResource(R.string.book_details_books_chapter_count),
                modifier = Modifier.padding(vertical = TextPadding).semantics { heading() },
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.primary,
            )
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(IndicatorHeight)
                    .background(MaterialTheme.colorScheme.primary, IndicatorShape),
            )
        }
    }
}
