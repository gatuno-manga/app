package com.gatuno.features.home.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.home.HomeActions
import com.gatuno.features.home.HomeContent
import com.gatuno.features.home.R

/** The text width of "Content widths" in DESIGN.md. */
private val CardMaxWidth = 720.dp
private val CardShape = RoundedCornerShape(GatunoRadius.lg)

/**
 * The request call to action (`App/Molecule/Cartão de chamada`, `HOME-C11`). It always asks for the
 * requests list: the app crate answers sign-in to a guest, and only the label says so here.
 * Offline it is disabled, with a note that says why (`HOME-O3`).
 */
@Composable
internal fun RequestCallToAction(
    content: HomeContent,
    actions: HomeActions,
    modifier: Modifier = Modifier,
) {
    val offline = content.connection == Connection.OFFLINE
    Box(modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
        Column(
            modifier =
                Modifier
                    .widthIn(max = CardMaxWidth)
                    .fillMaxWidth()
                    .background(LocalGatunoColors.current.secondary60, CardShape)
                    .border(1.dp, MaterialTheme.colorScheme.outline, CardShape)
                    .padding(GatunoSpacing.xl),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        ) {
            CardTexts(offline)
            AppButton(
                label = ButtonLabel(stringResource(labelOf(content.profile)), ActionIcons.Add),
                onClick = { actions.open(Destination.RequestsList) },
                modifier = Modifier.align(Alignment.End).padding(top = GatunoSpacing.md),
                state = if (offline) ButtonState.Disabled else ButtonState.Enabled,
            )
        }
    }
}

private fun labelOf(profile: ProfileSummary?): Int =
    if (profile == ProfileSummary.Guest) R.string.home_home_cta_sign_in_button else R.string.home_home_cta_button

@Composable
private fun CardTexts(
    offline: Boolean,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(
            text = stringResource(R.string.home_home_cta_title),
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Text(
            text = stringResource(R.string.home_home_cta_description),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        if (offline) {
            Text(
                text = stringResource(R.string.home_home_cta_offline_note),
                style = MaterialTheme.typography.labelMedium,
                color = LocalGatunoColors.current.textSecondary,
            )
        }
    }
}
