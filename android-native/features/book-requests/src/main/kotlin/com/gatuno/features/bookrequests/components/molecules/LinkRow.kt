package com.gatuno.features.bookrequests.components.molecules

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.features.bookrequests.R

private val TargetHeight = 48.dp

/**
 * The address of a request (`REQ-C4`), one 48 dp target as wide as the card (`REQ-A2`). Compose has no
 * role for a link, so its label says it, and its click what the tap does.
 */
@Composable
internal fun LinkRow(
    address: String,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val label = stringResource(R.string.book_requests_card_link, address)
    val scheme = MaterialTheme.colorScheme
    val underlined = MaterialTheme.typography.bodySmall.copy(textDecoration = TextDecoration.Underline)
    Box(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(GatunoRadius.sm))
            .clickable(onClickLabel = stringResource(R.string.book_requests_card_open), onClick = onOpen)
            .heightIn(min = TargetHeight)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.CenterStart,
    ) {
        CardLine(
            icon = ListIcons.Source,
            text = address,
            look = LineLook(underlined, scheme.onSurface, scheme.primary),
            modifier = Modifier.clearAndSetSemantics {},
        )
    }
}
