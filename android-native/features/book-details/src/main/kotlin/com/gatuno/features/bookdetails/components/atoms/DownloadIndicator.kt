package com.gatuno.features.bookdetails.components.atoms

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA
import com.gatuno.features.bookdetails.hint
import com.gatuno.features.bookdetails.label
import com.gatuno.features.bookdetails.percent

internal val DownloadTarget = 48.dp
private val IconSize = 18.dp
private val RingSize = 24.dp
private val RingWidth = 2.4.dp
private val GlyphSize = 10.dp
private const val TRACK_ALPHA = 0.1f
private const val TOP = -90f
private const val TURN = 360f
private const val PERCENT = 100f

/**
 * `Core/Atom/Capítulo/Download`: the state of the download of [chapter], drawn, in a target of 48 dp of
 * its own beside the one of the row. A screen reader is told the state, the chapter and what [tap]
 * does (`DOWN-A1`). The row says the state in words, so that it does not rest on the drawing.
 *
 * With a null [onTap], while chapters are picked, it is only drawn: the row is the one target.
 */
@Composable
internal fun DownloadIndicator(
    state: BookDetailsDownload,
    tap: BookDetailsTap,
    chapter: String,
    onTap: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val name = "${state.label()}, $chapter"
    val hint = stringResource(tap.hint)
    val target =
        if (onTap == null) {
            Modifier.clearAndSetSemantics {}
        } else {
            Modifier
                .clickable(onClickLabel = hint, role = Role.Button, onClick = onTap)
                .semantics { contentDescription = name }
        }
    Box(
        modifier =
            modifier
                .size(DownloadTarget)
                .clip(CircleShape)
                .then(target),
        contentAlignment = Alignment.Center,
    ) {
        val look = state.look()
        if (look.done != null) Ring(look.done, look.color)
        Icon(look.icon, contentDescription = null, Modifier.size(look.size), look.color)
    }
}

/** What an indicator draws: an icon, or a smaller one in a ring with the part that is [done]. */
@Immutable
private data class Look(
    val icon: ImageVector,
    val color: Color,
    val size: Dp = IconSize,
    val done: Float? = null,
)

@Composable
private fun BookDetailsDownload.look(): Look {
    val scheme = MaterialTheme.colorScheme
    val quiet = scheme.onSurface.copy(alpha = QUIET_ALPHA)
    return when (this) {
        BookDetailsDownload.NotDownloaded -> Look(DownloadIcons.Download, quiet)
        BookDetailsDownload.Queued -> Look(DownloadIcons.Queued, quiet)
        BookDetailsDownload.WaitingForUnmeteredNetwork -> Look(DownloadIcons.WaitingForNetwork, quiet)
        BookDetailsDownload.WaitingForConnection -> Look(DownloadIcons.WaitingForConnection, quiet)
        is BookDetailsDownload.Running -> Look(DownloadIcons.Pause, scheme.primary, GlyphSize, percent / PERCENT)
        // How far it was is not known, so the ring is empty.
        BookDetailsDownload.Paused -> Look(DownloadIcons.Resume, quiet, GlyphSize, done = 0f)
        is BookDetailsDownload.Failed -> Look(DownloadIcons.Failed, scheme.error)
        BookDetailsDownload.Done -> Look(DownloadIcons.Done, scheme.onSurface)
    }
}

@Composable
private fun Ring(
    done: Float,
    color: Color,
    modifier: Modifier = Modifier,
) {
    val track = MaterialTheme.colorScheme.onSurface.copy(alpha = TRACK_ALPHA)
    Canvas(modifier.size(RingSize)) {
        val width = RingWidth.toPx()
        val corner = Offset(width / 2, width / 2)
        val box = Size(size.width - width, size.height - width)
        drawArc(track, TOP, TURN, useCenter = false, topLeft = corner, size = box, style = Stroke(width))
        drawArc(color, TOP, TURN * done, useCenter = false, topLeft = corner, size = box, style = Stroke(width))
    }
}
