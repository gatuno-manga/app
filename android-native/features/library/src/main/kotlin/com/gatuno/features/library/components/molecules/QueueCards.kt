package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsNow
import com.gatuno.core.ffi.DownloadsPhase
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.library.AttentionLine
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryCommand
import com.gatuno.features.library.NowLine
import com.gatuno.features.library.R
import com.gatuno.features.library.booksText
import com.gatuno.features.library.components.atoms.ProgressBar
import com.gatuno.features.library.percent
import com.gatuno.features.library.progressText
import com.gatuno.features.library.titleText
import com.gatuno.features.library.whyText

private const val PERCENT = 100f

/** What runs, waits or is paused, with the one action for all of it. */
@Composable
internal fun NowCard(
    line: NowLine,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val now = line.now
    val paused = now.phase == DownloadsPhase.PAUSED
    val label = stringResource(if (paused) R.string.library_resume_all else R.string.library_pause_all)
    val asked = if (paused) DownloadsAction.RESUME else DownloadsAction.PAUSE
    CardFrame(modifier) {
        CardHead(now.titleText(), now.booksText(), CardAction(label) { actions.send(LibraryCommand.Act(asked)) })
        Progress(now)
    }
}

/** How far the running chapters are. What waits has no file on its way, so it has words and no bar. */
@Composable
private fun Progress(
    now: DownloadsNow,
    modifier: Modifier = Modifier,
) {
    val text = now.progressText() ?: return
    val percent = now.percent
    Column(
        modifier = modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GatunoSpacing.sm)) {
            Text(text, Modifier.weight(1f), style = MaterialTheme.typography.labelSmall)
            percent?.let {
                Text(stringResource(R.string.library_percent, it), style = MaterialTheme.typography.labelSmall)
            }
        }
        val runs = now.phase == DownloadsPhase.DOWNLOADING
        val color = if (runs) MaterialTheme.colorScheme.primary else LocalGatunoColors.current.textSecondary
        percent?.let { ProgressBar(it / PERCENT, color) }
    }
}

/** What failed and why, with Try again for all of it. */
@Composable
internal fun AttentionCard(
    line: AttentionLine,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val failed = line.attention
    val label = stringResource(R.string.library_retry_all, failed.chapters.toInt())
    CardFrame(modifier) {
        CardHead(
            title = failed.titleText(),
            detail = failed.whyText(),
            action = CardAction(label) { actions.send(LibraryCommand.Act(DownloadsAction.RETRY)) },
        )
    }
}
