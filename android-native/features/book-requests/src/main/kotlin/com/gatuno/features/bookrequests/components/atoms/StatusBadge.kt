package com.gatuno.features.bookrequests.components.atoms

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookRequestStatus
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookrequests.R

private val Pill = RoundedCornerShape(GatunoRadius.pill)
private val VerticalPadding = 6.dp

/** `Core/Atom/Tag`, Type=Pending, Approved or Rejected: what was decided, in a word and a colour (`REQ-A3`). */
@Composable
internal fun StatusBadge(
    status: BookRequestStatus,
    modifier: Modifier = Modifier,
) {
    val colors = LocalGatunoColors.current
    val (fill, border) =
        when (status) {
            BookRequestStatus.PENDING -> colors.warning15 to colors.warning40
            BookRequestStatus.APPROVED -> colors.success15 to colors.success40
            BookRequestStatus.REJECTED -> colors.danger15 to colors.danger40
            BookRequestStatus.UNKNOWN -> colors.hover to MaterialTheme.colorScheme.outline
        }
    Text(
        text = stringResource(status.nameRes()),
        modifier =
            modifier
                .background(fill, Pill)
                .border(1.dp, border, Pill)
                .padding(horizontal = GatunoSpacing.md, vertical = VerticalPadding),
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

@StringRes
private fun BookRequestStatus.nameRes(): Int =
    when (this) {
        BookRequestStatus.PENDING -> R.string.book_requests_status_pending
        BookRequestStatus.APPROVED -> R.string.book_requests_status_approved
        BookRequestStatus.REJECTED -> R.string.book_requests_status_rejected
        BookRequestStatus.UNKNOWN -> R.string.book_requests_status_unknown
    }
