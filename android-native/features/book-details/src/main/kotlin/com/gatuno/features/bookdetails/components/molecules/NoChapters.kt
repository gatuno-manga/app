package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.R

private val IconSize = 64.dp

/** A book the server has no chapter of. It is an item of the page, so it does not scroll on its own. */
@Composable
internal fun NoChapters(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.fillMaxWidth().padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(ShellIcons.Browse, contentDescription = null, Modifier.size(IconSize), LocalGatunoColors.current.textMuted)
        Text(
            text = stringResource(R.string.book_details_no_chapters),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.Center,
        )
    }
}
