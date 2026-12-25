package com.gatuno.features.authentication.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.state.ToggleableState
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.templates.SubPageColumn
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.GatunoTextStyles
import com.gatuno.featureapi.window.SecureWindow
import com.gatuno.features.authentication.BackupCodeList
import com.gatuno.features.authentication.CodesKept
import com.gatuno.features.authentication.MfaActions
import com.gatuno.features.authentication.MfaPage
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.components.atoms.AppCheckboxRow
import com.gatuno.features.authentication.components.molecules.SecretBox
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.features.authentication.spelledCode

private const val CODES_PER_ROW = 2

/** The backup codes, shown this once: the user says they are saved before the page goes on. */
@Composable
internal fun BackupCodesSection(
    page: MfaPage,
    codes: BackupCodeList?,
    actions: MfaActions,
    modifier: Modifier = Modifier,
) {
    val parts = remember { FormParts() }
    SecureWindow()
    SubPageColumn(modifier.onSizeChanged { parts.viewportHeight = it.height }) {
        CodesHeader()
        if (codes != null) CodesBox(codes)
        CodesButtons(codes, actions)
        CodesKeptPart(page.kept, actions)
    }
}

/** A heading that is announced when it appears (`SET-A3`). */
@Composable
private fun CodesHeader() {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(
            text = stringResource(R.string.authentication_mfa_backup_codes_title),
            modifier =
                Modifier.semantics {
                    heading()
                    liveRegion = LiveRegionMode.Polite
                },
            style = MaterialTheme.typography.titleLarge,
        )
        Text(
            text = stringResource(R.string.authentication_mfa_backup_codes_warning),
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

/** Two codes in a row, or one where a large font leaves no room for two. A screen reader spells them. */
@Composable
private fun CodesBox(codes: BackupCodeList) {
    val hyphen = stringResource(R.string.authentication_mfa_backup_code_hyphen)
    SecretBox {
        BoxWithConstraints {
            // At least half of the row, and the whole code always: a cut code is a lost one.
            val half = Modifier.widthIn(min = (maxWidth - GatunoSpacing.lg) / CODES_PER_ROW)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
                verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
                maxItemsInEachRow = CODES_PER_ROW,
            ) {
                codes.codes.forEach { code ->
                    Text(
                        text = code,
                        modifier = half.semantics { contentDescription = spelledCode(code, hyphen) },
                        style = GatunoTextStyles.mono,
                    )
                }
            }
        }
    }
}

@Composable
private fun CodesButtons(
    codes: BackupCodeList?,
    actions: MfaActions,
) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        AppOutlinedButton(
            ButtonLabel(stringResource(R.string.authentication_mfa_share_codes), ActionIcons.Share),
            { codes?.let { actions.share(it.text) } },
            Modifier.fillMaxWidth(),
        )
        AppOutlinedButton(
            ButtonLabel(stringResource(R.string.authentication_mfa_copy_codes), ActionIcons.Copy),
            { codes?.let { actions.copy(it.text) } },
            Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun CodesKeptPart(
    kept: CodesKept,
    actions: MfaActions,
) {
    val saved = kept == CodesKept.Yes
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        AppCheckboxRow(
            label = stringResource(R.string.authentication_mfa_saved_confirm),
            state = ToggleableState(saved),
            onToggle = { actions.keep(if (saved) CodesKept.No else CodesKept.Yes) },
        )
        AppButton(
            label = ButtonLabel(stringResource(R.string.authentication_mfa_done_button)),
            onClick = actions.done,
            modifier = Modifier.fillMaxWidth(),
            state = if (saved) ButtonState.Enabled else ButtonState.Disabled,
        )
    }
}
