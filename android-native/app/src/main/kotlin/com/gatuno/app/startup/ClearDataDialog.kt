package com.gatuno.app.startup

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.app.R
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.gatunoColors
import com.gatuno.designsystem.R as DesignR

/** What "clear app data" deletes, in the order the dialog lists it. */
private val LostData =
    listOf(
        R.string.app_init_error_clear_lost_downloads,
        R.string.app_init_error_clear_lost_progress,
        R.string.app_init_error_clear_lost_lock,
        R.string.app_init_error_clear_lost_session,
    )

/**
 * The confirmation of "clear app data": it lists what is lost. Only the confirm button calls
 * [onConfirm]; the cancel button, a tap outside and back all call [onCancel].
 */
@Composable
internal fun ClearDataDialog(
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.xl)
    AlertDialog(
        onDismissRequest = onCancel,
        confirmButton = {
            AppTextButton(
                label = ButtonLabel(stringResource(R.string.app_init_error_clear_confirm)),
                onClick = onConfirm,
                tone = AppTextButtonTone.Danger,
            )
        },
        modifier = modifier.border(1.dp, gatunoColors().text10, shape),
        dismissButton = {
            AppTextButton(label = ButtonLabel(stringResource(DesignR.string.common_cancel)), onClick = onCancel)
        },
        title = { Text(stringResource(R.string.app_init_error_clear_title)) },
        text = { LostDataList() },
        shape = shape,
        containerColor = MaterialTheme.colorScheme.surface,
    )
}

@Composable
private fun LostDataList() {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(stringResource(R.string.app_init_error_clear_body))
        LostData.forEach { item -> Text("\u2022 ${stringResource(item)}") }
    }
}
