package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius

private val Target = 48.dp
private val Tile = 40.dp
private val IconSize = 20.dp

/** A choice of a segmented control that is an icon, named [label]. */
@Composable
internal fun IconSegment(
    icon: ImageVector,
    label: String,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    Box(
        modifier =
            modifier
                .size(Target)
                .selectable(chosen, role = Role.RadioButton, onClick = onChoose)
                .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        val shape = RoundedCornerShape(GatunoRadius.md)
        Box(
            modifier =
                Modifier
                    .size(
                        Tile,
                    ).clip(shape)
                    .then(if (chosen) Modifier.background(scheme.primary) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, null, Modifier.size(IconSize), if (chosen) scheme.onPrimary else scheme.onSurface)
        }
    }
}
