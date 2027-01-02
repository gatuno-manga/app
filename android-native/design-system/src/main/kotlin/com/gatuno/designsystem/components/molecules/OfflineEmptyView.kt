package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.ArrowLeftIcon
import com.gatuno.designsystem.components.WifiOffIcon
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState

private val OfflineIconSize = 64.dp

/**
 * Shown in place of content that is not saved on the device while the app is offline. [retry] is
 * [ButtonState.Loading] while the retry's work runs; the screen reloads when the server is back.
 * The title and the message are announced when they appear.
 *
 * A screen with no back bar of its own passes [onBack], which draws a back arrow at the top
 * start. The view is then the whole screen, so it is a pane, whose name a screen reader announces
 * when the pane appears: a live region alone was lost to the arrow, which takes the focus at that
 * moment. The name is the title and then the message, in one announcement, because a live region
 * is announced at a time of its own, often before the pane. Neither text is a live region there,
 * so neither is spoken twice.
 *
 * [footer] is drawn under the Retry button, for a note that belongs to the retry (the reader's
 * "Still offline.").
 */
@Composable
fun OfflineEmptyView(
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
    onBack: (() -> Unit)? = null,
    footer: (@Composable () -> Unit)? = null,
) {
    val action = EmptyAction(ButtonLabel(stringResource(R.string.error_retry)), onRetry, retry)
    val spec = offlineSpec(stringResource(R.string.offline_empty_message), action).copy(footer = footer)
    if (onBack == null) {
        EmptyMessage(spec, modifier)
    } else {
        Box(modifier.fillMaxSize().semantics { paneTitle = "${spec.title}. ${spec.message}" }) {
            EmptyMessage(spec.copy(titleModifier = Modifier, messageModifier = Modifier))
            AppIconButton(
                icon = ArrowLeftIcon,
                contentDescription = stringResource(R.string.error_back),
                onClick = onBack,
                modifier = Modifier.align(Alignment.TopStart),
            )
        }
    }
}

/**
 * The same for a page that has nothing it could save, so [message] does not speak of saved data. The
 * page has its own back bar.
 */
@Composable
fun OfflineEmptyView(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
) {
    val action = EmptyAction(ButtonLabel(stringResource(R.string.error_retry)), onRetry, retry)
    EmptyMessage(offlineSpec(message, action), modifier)
}

@Composable
private fun offlineSpec(
    message: String,
    action: EmptyAction,
): EmptySpec {
    SilenceOfflineBanner()
    return EmptySpec(
        icon = WifiOffIcon,
        iconSize = OfflineIconSize,
        title = stringResource(R.string.offline_empty_title),
        message = message,
        action = action,
        titleModifier = Announced,
        messageModifier = Announced,
    )
}

private val Announced = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
