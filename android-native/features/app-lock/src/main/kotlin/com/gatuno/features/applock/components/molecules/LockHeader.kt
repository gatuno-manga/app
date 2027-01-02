package com.gatuno.features.applock.components.molecules

import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.applock.R
import com.gatuno.features.applock.UnlockProof
import com.gatuno.designsystem.R as DesignR

private val LogoSize = 80.dp

/** The logo, "Gatuno is locked" and what the user needs to go on. The title is announced (`LOCK-A1`). */
@Composable
internal fun LockHeader(
    proof: UnlockProof,
    modifier: Modifier = Modifier,
) {
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Image(
            painter = painterResource(DesignR.drawable.gatuno_logo),
            contentDescription = null,
            modifier = Modifier.size(LogoSize),
        )
        Spacer(Modifier.height(GatunoSpacing.lg))
        LockTitle()
        Spacer(Modifier.height(GatunoSpacing.sm))
        Text(
            text = stringResource(proof.descriptionRes()),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onBackground,
            textAlign = TextAlign.Center,
        )
    }
}

/** The first thing a screen reader says of the cover: a heading, announced when it appears. */
@Composable
private fun LockTitle() {
    Text(
        text = stringResource(R.string.app_lock_app_lock_locked_title),
        modifier =
            Modifier.semantics {
                heading()
                liveRegion = LiveRegionMode.Polite
            },
        style = MaterialTheme.typography.headlineSmall,
        color = MaterialTheme.colorScheme.onBackground,
        textAlign = TextAlign.Center,
    )
}

@StringRes
private fun UnlockProof.descriptionRes(): Int =
    when (this) {
        UnlockProof.DeviceCredential -> R.string.app_lock_app_lock_locked_desc
        UnlockProof.BiometricOnly -> R.string.app_lock_app_lock_locked_desc_biometric_only
    }
