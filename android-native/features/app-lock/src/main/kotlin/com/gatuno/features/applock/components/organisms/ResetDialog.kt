package com.gatuno.features.applock.components.organisms

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.gatunoColors
import com.gatuno.features.applock.R
import com.gatuno.designsystem.R as DesignR

/**
 * Asks before the reset: what ends and what is kept. Only the confirm button calls [onConfirm]; the
 * cancel button, a tap outside and back all call [onCancel]. Its window is as secure as the one below.
 */
@Composable
internal fun ResetDialog(
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.xl)
    AlertDialog(
        onDismissRequest = onCancel,
        confirmButton = {
            AppTextButton(
                label = ButtonLabel(stringResource(R.string.app_lock_cover_reset_confirm)),
                onClick = onConfirm,
                tone = AppTextButtonTone.Danger,
            )
        },
        modifier = modifier.border(1.dp, gatunoColors().text10, shape),
        dismissButton = {
            AppTextButton(label = ButtonLabel(stringResource(DesignR.string.common_cancel)), onClick = onCancel)
        },
        text = { Question() },
        shape = shape,
        containerColor = MaterialTheme.colorScheme.surface,
    )
}

/** The title scrolls with the text: in a low window with a large font the two do not fit above the buttons. */
@Composable
private fun Question() {
    Column(
        modifier = Modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        Text(
            text = stringResource(R.string.app_lock_cover_reset_title),
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Text(
            text = stringResource(R.string.app_lock_cover_reset_text),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}
