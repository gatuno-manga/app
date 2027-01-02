package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.features.bookdetails.R

/**
 * The controls over the chapters. The order button shows the order of the list, and a tap switches to
 * the other one (`BOOK-C14`). [select] is the slot of the Select button (#580).
 */
@Composable
internal fun ChapterControls(
    order: BookDetailsOrder,
    onOrder: (BookDetailsOrder) -> Unit,
    modifier: Modifier = Modifier,
    select: @Composable () -> Unit = {},
) {
    val text = stringResource(order.text)
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        select()
        Spacer(Modifier.weight(1f))
        AppTextButton(
            label =
                ButtonLabel(
                    text = text,
                    icon = ChapterIcons.Order,
                    spokenName = stringResource(R.string.book_details_order_label, text),
                ),
            onClick = { onOrder(order.other) },
        )
    }
}

private val BookDetailsOrder.text: Int
    get() =
        when (this) {
            BookDetailsOrder.ASCENDING -> R.string.book_details_order_ascending
            BookDetailsOrder.DESCENDING -> R.string.book_details_order_descending
        }

private val BookDetailsOrder.other: BookDetailsOrder
    get() =
        when (this) {
            BookDetailsOrder.ASCENDING -> BookDetailsOrder.DESCENDING
            BookDetailsOrder.DESCENDING -> BookDetailsOrder.ASCENDING
        }
