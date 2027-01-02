package com.gatuno.features.applock.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.organisms.ConfirmDialog
import com.gatuno.designsystem.components.organisms.DangerQuestion
import com.gatuno.features.applock.R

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
    val question =
        DangerQuestion(
            title = stringResource(R.string.app_lock_cover_reset_title),
            text = stringResource(R.string.app_lock_cover_reset_text),
            confirm = stringResource(R.string.app_lock_cover_reset_confirm),
        )
    ConfirmDialog(question, onConfirm, onCancel, modifier)
}
