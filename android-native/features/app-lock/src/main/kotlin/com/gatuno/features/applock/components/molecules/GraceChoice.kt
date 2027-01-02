package com.gatuno.features.applock.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.AppLockGrace
import com.gatuno.designsystem.components.molecules.AppRadioRow
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.applock.R

/**
 * How long the app may be away before it locks (`LOCK-C3`). A screen reader finds one radio group with
 * the name of the title. [current] is null when the stored value is none of the list.
 */
@Composable
internal fun GraceChoice(
    current: AppLockGrace?,
    onChoose: (AppLockGrace) -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = stringResource(R.string.app_lock_app_lock_grace_title)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(title, Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleMedium)
        Column(Modifier.selectableGroup().semantics { contentDescription = title }) {
            AppLockGrace.entries.forEach { grace ->
                AppRadioRow(stringResource(grace.label()), grace == current, { onChoose(grace) })
            }
        }
    }
}

private fun AppLockGrace.label(): Int =
    when (this) {
        AppLockGrace.IMMEDIATELY -> R.string.app_lock_app_lock_grace_immediately
        AppLockGrace.THIRTY_SECONDS -> R.string.app_lock_app_lock_grace_thirty_seconds
        AppLockGrace.ONE_MINUTE -> R.string.app_lock_app_lock_grace_one_minute
        AppLockGrace.FIVE_MINUTES -> R.string.app_lock_app_lock_grace_five_minutes
        AppLockGrace.FIFTEEN_MINUTES -> R.string.app_lock_app_lock_grace_fifteen_minutes
    }
