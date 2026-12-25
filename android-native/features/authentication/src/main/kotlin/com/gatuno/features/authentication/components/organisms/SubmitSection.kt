package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.core.ffi.FormActivity
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * The action of the form and the link to the other screen (`AUTH-C21`). The button is never
 * disabled for what was typed: a submit answers it. The link waits while a submit runs: the screen
 * that sent it has to be there to act on the answer. Back is the way to give up.
 */
@Composable
internal fun SubmitSection(
    submit: FormAction,
    link: FormAction?,
    activity: FormActivity,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        AppButton(
            label = ButtonLabel(submit.label),
            onClick = submit.onClick,
            modifier = Modifier.fillMaxWidth(),
            state = if (activity == FormActivity.BUSY) ButtonState.Loading else ButtonState.Enabled,
        )
        if (link != null) {
            AppTextButton(
                label = ButtonLabel(link.label),
                onClick = link.onClick,
                modifier = Modifier.fillMaxWidth(),
                tone = AppTextButtonTone.Primary,
                state = if (activity == FormActivity.BUSY) ButtonState.Disabled else ButtonState.Enabled,
            )
        }
    }
}
