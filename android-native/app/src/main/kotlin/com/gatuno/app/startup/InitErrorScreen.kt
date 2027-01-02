package com.gatuno.app.startup

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.app.R
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.GatunoTextStyles
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The widest the column of the screen gets; narrower windows fill it. */
private val ColumnMaxWidth = 480.dp

/** What the three actions of the init-error screen call. */
@Immutable
internal data class InitErrorActions(
    val onExportLogs: () -> Unit,
    val onRetry: () -> Unit,
    val onClearData: () -> Unit,
)

/**
 * The screen of a failed init (#564): the cause, then Retry, the log export and "clear app
 * data", in the order of the frame of #388, so the two actions that lose nothing come first
 * and the one that deletes is last. It works with no `Core`. While the data is being cleared
 * the first two are off and the third shows its loading state. Clearing asks first; only the
 * confirm button of the dialog calls [InitErrorActions.onClearData].
 */
@Composable
internal fun InitErrorScreen(
    state: StartupState.Failed,
    notice: InitErrorNotice?,
    actions: InitErrorActions,
    modifier: Modifier = Modifier,
) {
    var confirming by rememberSaveable { mutableStateOf(false) }
    // While the data is being cleared nothing may leave the screen half-way.
    BackHandler(enabled = state.busy == InitErrorBusy.Clearing) {}
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box(Modifier.windowInsetsPadding(WindowInsets.safeDrawing), contentAlignment = Alignment.Center) {
            InitErrorColumn(
                cause = stringResource(state.error.messageRes()),
                notice = notice,
                busy = state.busy,
                actions = actions.copy(onClearData = { confirming = true }),
            )
        }
    }
    if (confirming) {
        ClearDataDialog(
            onConfirm = {
                confirming = false
                actions.onClearData()
            },
            onCancel = { confirming = false },
        )
    }
}

@Composable
private fun InitErrorColumn(
    cause: String,
    notice: InitErrorNotice?,
    busy: InitErrorBusy,
    actions: InitErrorActions,
) {
    Column(
        modifier =
            Modifier
                .verticalScroll(rememberScrollState())
                .widthIn(max = ColumnMaxWidth)
                .fillMaxWidth()
                .padding(GatunoSpacing.x2l),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        Text(
            text = stringResource(R.string.app_init_error_title),
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.headlineSmall,
        )
        Text(
            text = stringResource(R.string.app_init_error_explanation),
            style = MaterialTheme.typography.bodyLarge,
            color = LocalGatunoColors.current.textSecondary,
        )
        CauseBox(cause)
        if (notice != null) Notice(notice)
        InitErrorButtons(busy, actions)
    }
}

/** The cause in words. The error's name is never shown. */
@Composable
private fun CauseBox(cause: String) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    Text(
        text = cause,
        modifier =
            Modifier
                .fillMaxWidth()
                .border(1.dp, MaterialTheme.colorScheme.outline, shape)
                .padding(GatunoSpacing.lg),
        style = GatunoTextStyles.mono,
    )
}

/** Why the last action did nothing, announced when it appears. */
@Composable
private fun Notice(notice: InitErrorNotice) {
    Text(
        text = stringResource(notice.messageRes),
        modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.error,
    )
}

@Composable
private fun InitErrorButtons(
    busy: InitErrorBusy,
    actions: InitErrorActions,
) {
    val wide = Modifier.fillMaxWidth()
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        AppButton(
            label = ButtonLabel(stringResource(R.string.app_init_error_retry)),
            onClick = actions.onRetry,
            modifier = wide,
            state = busy.stateOf(InitErrorBusy.Retrying),
        )
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.app_init_error_export_logs)),
            onClick = actions.onExportLogs,
            modifier = wide,
            state = busy.stateOf(null),
        )
        AppTextButton(
            label = ButtonLabel(stringResource(R.string.app_init_error_clear_data)),
            onClick = actions.onClearData,
            modifier = wide,
            tone = AppTextButtonTone.Danger,
            state = busy.stateOf(InitErrorBusy.Clearing),
        )
    }
}

/** The state of the button that starts [own]: loading while it runs, off while another does. */
private fun InitErrorBusy.stateOf(own: InitErrorBusy?): ButtonState =
    when (this) {
        InitErrorBusy.Idle -> ButtonState.Enabled
        own -> ButtonState.Loading
        else -> ButtonState.Disabled
    }
