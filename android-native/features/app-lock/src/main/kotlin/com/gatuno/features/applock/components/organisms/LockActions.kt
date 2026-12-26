package com.gatuno.features.applock.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.applock.CoverCommand
import com.gatuno.features.applock.LockCallbacks
import com.gatuno.features.applock.LockCoverState
import com.gatuno.features.applock.R
import com.gatuno.features.applock.ResetOffer
import com.gatuno.features.applock.UnlockLabel

/**
 * Unlock, or "try again" after a failure, and under it the way out while no prompt can run. The one
 * whose command runs is busy and keeps its name (`LOCK-A4`); the other is off.
 */
@Composable
internal fun LockActions(
    state: LockCoverState,
    callbacks: LockCallbacks,
    modifier: Modifier = Modifier,
) {
    val wide = Modifier.fillMaxWidth()
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        AppButton(
            label = ButtonLabel(stringResource(state.unlockLabel.labelRes())),
            onClick = callbacks.onUnlock,
            modifier = wide,
            state = state.stateOf(CoverCommand.Unlock),
        )
        if (state.reset != ResetOffer.None || state.running == CoverCommand.Reset) {
            AppTextButton(
                label = ButtonLabel(stringResource(R.string.app_lock_cover_reset)),
                onClick = callbacks.onReset,
                modifier = wide,
                tone = AppTextButtonTone.Danger,
                state = state.stateOf(CoverCommand.Reset),
            )
        }
    }
}

private fun LockCoverState.stateOf(own: CoverCommand): ButtonState =
    when (running) {
        null -> ButtonState.Enabled
        own -> ButtonState.Loading
        else -> ButtonState.Disabled
    }

@StringRes
private fun UnlockLabel.labelRes(): Int =
    when (this) {
        UnlockLabel.Unlock -> R.string.app_lock_app_lock_unlock_button
        UnlockLabel.TryAgain -> R.string.app_lock_app_lock_retry_button
    }
