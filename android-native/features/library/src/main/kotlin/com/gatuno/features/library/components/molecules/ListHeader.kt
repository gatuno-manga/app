package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.features.library.R
import com.gatuno.features.library.booksText
import com.gatuno.features.library.text

/** How many books there are, and the button of the sorts, which says the current one. */
@Composable
internal fun ListHeader(
    books: Int,
    sort: DownloadsSort,
    onSort: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val current = stringResource(sort.text)
    FlowRow(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        PartTitle(booksText(books))
        AppTextButton(
            label = ButtonLabel(current, ChapterIcons.Order, stringResource(R.string.library_sort_by, current)),
            onClick = onSort,
        )
    }
}
