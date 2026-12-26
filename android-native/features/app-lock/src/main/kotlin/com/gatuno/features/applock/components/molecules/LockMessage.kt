package com.gatuno.features.applock.components.molecules

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.gatuno.features.applock.CoverMessage
import com.gatuno.features.applock.messageRes

/** How the last command failed, announced when it appears. Closing the prompt is no error (`LOCK-C7`). */
@Composable
internal fun LockMessage(
    message: CoverMessage,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    Text(
        text = stringResource(message.messageRes()),
        modifier = modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        style = MaterialTheme.typography.bodySmall,
        color = if (message == CoverMessage.Cancelled) scheme.onSurfaceVariant else scheme.error,
        textAlign = TextAlign.Center,
    )
}
