package com.gatuno.designsystem.components.molecules

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.WifiOffIcon
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState

private val OfflineIconSize = 64.dp

/**
 * Shown in place of content that is not saved on the device while the app is offline. [retry] is
 * [ButtonState.Loading] while the retry's work runs; the screen reloads when the server is back.
 */
@Composable
fun OfflineEmptyView(
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
) {
    val spec =
        EmptySpec(
            icon = WifiOffIcon,
            iconSize = OfflineIconSize,
            title = stringResource(R.string.offline_empty_title),
            message = stringResource(R.string.offline_empty_message),
            action = EmptyAction(ButtonLabel(stringResource(R.string.error_retry)), onRetry, retry),
        )
    EmptyMessage(spec, modifier)
}
