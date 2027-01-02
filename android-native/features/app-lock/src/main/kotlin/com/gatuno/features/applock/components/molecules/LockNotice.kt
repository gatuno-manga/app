package com.gatuno.features.applock.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.NoteIcons
import com.gatuno.designsystem.theme.GatunoSpacing

private val IconSize = 24.dp

/**
 * Says something of the page that is not about one control: that the device has no screen lock, or
 * that a choice went back to its default. Both can come while the page is open, so it is a live
 * region (`LOCK-A2`).
 */
@Composable
internal fun LockNotice(
    text: String,
    modifier: Modifier = Modifier,
) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        Icon(NoteIcons.Info, contentDescription = null, modifier = Modifier.size(IconSize))
        Text(
            text = text,
            modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
