package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarData
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarVisuals
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.ceil

/** What the Material 3 snackbar keeps free outside itself, on both sides. */
private val OuterPadding = 24.dp
private val SnackbarMaxWidth = 600.dp

/** What the Material 3 snackbar keeps free around the message (16, 8 and 8 dp) and in the action (12 dp a side). */
private val InnerPadding = 56.dp

/** With more lines than this beside the action, the snackbar is lower with the action under the message. */
private const val LINES_BESIDE_ACTION = 3

/**
 * Where the messages of [state] show, in the colours of the app. The action sits beside the message,
 * and under it when that leaves the message too little room, as at a large font scale.
 */
@Composable
fun AppSnackbarHost(
    state: SnackbarHostState,
    modifier: Modifier = Modifier,
) {
    SnackbarHost(state, modifier) { data ->
        if (data.visuals.actionLabel == null) {
            AppSnackbar(data, actionOnNewLine = false)
        } else {
            BoxWithConstraints { AppSnackbar(data, actionOnNewLine = !fitsBesideAction(data.visuals, maxWidth)) }
        }
    }
}

@Composable
private fun AppSnackbar(
    data: SnackbarData,
    actionOnNewLine: Boolean,
) {
    Snackbar(
        snackbarData = data,
        actionOnNewLine = actionOnNewLine,
        containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
        contentColor = MaterialTheme.colorScheme.onSurface,
        actionColor = MaterialTheme.colorScheme.primary,
    )
}

/** Whether the message keeps its words whole, in few lines, beside the action in a host of [hostWidth]. */
@Composable
internal fun fitsBesideAction(
    visuals: SnackbarVisuals,
    hostWidth: Dp,
): Boolean {
    val measurer = rememberTextMeasurer()
    val typography = MaterialTheme.typography
    val action = measurer.measure(visuals.actionLabel.orEmpty(), typography.labelLarge).size.width
    val room =
        with(LocalDensity.current) {
            (minOf(hostWidth - OuterPadding, SnackbarMaxWidth) - InnerPadding).roundToPx() - action
        }
    if (room <= 0) return false
    val message = measurer.measure(visuals.message, typography.bodyMedium, constraints = Constraints(maxWidth = room))
    val longestWord = ceil(message.multiParagraph.intrinsics.minIntrinsicWidth)
    return message.lineCount <= LINES_BESIDE_ACTION && longestWord <= room
}
