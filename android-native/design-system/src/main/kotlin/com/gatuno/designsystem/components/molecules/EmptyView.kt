package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val DefaultIconSize = 48.dp

/**
 * What an empty-style message draws; the empty view and the offline empty view differ only here.
 * [titleModifier] and [messageModifier] are added to the two texts.
 */
@Immutable
internal data class EmptySpec(
    val icon: ImageVector,
    val iconSize: Dp,
    val title: String,
    val message: String,
    val action: EmptyAction?,
    val footer: (@Composable () -> Unit)? = null,
    val titleModifier: Modifier = Modifier,
    val messageModifier: Modifier = Modifier,
)

/** A centred icon, title and message for a screen with nothing to show yet. */
@Composable
fun EmptyView(
    icon: ImageVector,
    title: String,
    message: String,
    modifier: Modifier = Modifier,
    action: EmptyAction? = null,
) {
    EmptyMessage(EmptySpec(icon, DefaultIconSize, title, message, action), modifier)
}

@Composable
internal fun EmptyMessage(
    spec: EmptySpec,
    modifier: Modifier = Modifier,
) {
    CenteredMessage(modifier) {
        // Decorative: the title says it, so the icon has no description.
        Icon(
            imageVector = spec.icon,
            contentDescription = null,
            modifier = Modifier.size(spec.iconSize),
            tint = LocalGatunoColors.current.textMuted,
        )
        EmptyTexts(spec)
        spec.action?.let {
            Spacer(Modifier.height(GatunoSpacing.x2l))
            AppButton(it.label, it.onClick, state = it.state)
        }
        spec.footer?.invoke()
    }
}

@Composable
private fun EmptyTexts(spec: EmptySpec) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(Modifier.height(GatunoSpacing.lg))
        Text(
            text = spec.title,
            modifier = spec.titleModifier.fillMaxWidth().semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(GatunoSpacing.sm))
        Text(
            text = spec.message,
            modifier = spec.messageModifier.fillMaxWidth(),
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
    }
}
