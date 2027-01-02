package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsPhase
import com.gatuno.core.ffi.BookDetailsStrip
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ProgressBar
import com.gatuno.designsystem.download.sizeText
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA

private const val WHOLE = 100
private val CountsRoom = 112.dp

/**
 * `App/Organism/Livro/Resumo de downloads`: what of the book is on the device, the one action that fits it,
 * and above the bar what the bar measures. With nothing running or waiting there is no bar. A tap on the
 * card opens the downloads of all books.
 */
@Composable
internal fun DownloadSummary(
    strip: BookDetailsStrip,
    onOpen: () -> Unit,
    onAction: (BookDetailsAction) -> Unit,
    modifier: Modifier = Modifier,
    language: String? = null,
) {
    Column(
        modifier = modifier.fillMaxWidth().card(onOpen).padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        // The counts wrap beside the button, which goes under them when they would have too little room.
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Counts(strip, language, Modifier.weight(1f).widthIn(min = CountsRoom))
            strip.action?.let { action ->
                AppOutlinedButton(ButtonLabel(action.stripText(strip.phase)), { onAction(action) })
            }
        }
        Activity(strip)
    }
}

/** The look of the card of a chapter, and the whole of it a button. */
@Composable
private fun Modifier.card(onOpen: () -> Unit): Modifier {
    val shape = RoundedCornerShape(GatunoRadius.lg)
    return clip(shape)
        .background(LocalGatunoColors.current.secondary60)
        .border(1.dp, MaterialTheme.colorScheme.outline, shape)
        .clickable(
            onClickLabel = stringResource(R.string.book_details_books_downloads_open),
            role = Role.Button,
            onClick = onOpen,
        )
}

/** "12 of 120 chapters downloaded", and the size with what stopped. */
@Composable
private fun Counts(
    strip: BookDetailsStrip,
    language: String?,
    modifier: Modifier = Modifier,
) {
    val done = strip.downloaded.toInt()
    val total = strip.total?.toInt()
    val title = countsTitle(done, total, language)
    val size = sizeText(strip.sizeBytes)
    val stopped = strip.phase.stopped()
    Column(modifier) {
        Text(title, style = MaterialTheme.typography.labelLarge)
        Small(
            if (stopped == null) {
                stringResource(R.string.book_details_books_downloads_on_device, size)
            } else {
                stringResource(R.string.book_details_books_downloads_portion, size, stopped)
            },
        )
    }
}

/** What is on the device, of the one language listed when there is one. */
@Composable
private fun countsTitle(
    done: Int,
    total: Int?,
    language: String?,
): String =
    when {
        total == null && language == null ->
            pluralStringResource(R.plurals.book_details_books_downloads_summary, done, done)
        total == null ->
            pluralStringResource(R.plurals.book_details_books_downloads_summary_in, done, done, language.orEmpty())
        language == null ->
            pluralStringResource(R.plurals.book_details_books_downloads_summary_of_total, total, total, done)
        else ->
            pluralStringResource(
                R.plurals.book_details_books_downloads_summary_of_total_in,
                total,
                total,
                done,
                language,
            )
    }

@Composable
private fun BookDetailsPhase.stopped(): String? =
    when (this) {
        is BookDetailsPhase.Paused -> plural(R.plurals.book_details_books_downloads_phase_paused, chapters)
        is BookDetailsPhase.Failed -> plural(R.plurals.book_details_books_downloads_phase_failed, chapters)
        else -> null
    }

/** What the bar measures: the files of the chapters that run or wait. */
@Composable
private fun Activity(
    strip: BookDetailsStrip,
    modifier: Modifier = Modifier,
) {
    val phase = strip.phase
    val words =
        when (phase) {
            is BookDetailsPhase.Downloading ->
                plural(R.plurals.book_details_books_downloads_phase_active, phase.chapters)
            is BookDetailsPhase.WaitingForUnmeteredNetwork ->
                plural(R.plurals.book_details_books_downloads_phase_waiting_wifi, phase.chapters)
            is BookDetailsPhase.WaitingForConnection ->
                plural(R.plurals.book_details_books_downloads_phase_waiting_connection, phase.chapters)
            else -> return
        }
    val planned = strip.filesPlanned.toInt()
    val part = if (planned == 0) 0f else (strip.filesFinished.toFloat() / planned).coerceAtMost(1f)
    val scheme = MaterialTheme.colorScheme
    val color = if (phase is BookDetailsPhase.Downloading) scheme.primary else scheme.onSurface.copy(QUIET_ALPHA)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Row(horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
            Small(words, Modifier.weight(1f))
            Small(stringResource(R.string.book_details_books_downloads_percent, (part * WHOLE).toInt()))
        }
        ProgressBar(part, color)
    }
}

@Composable
private fun plural(
    id: Int,
    chapters: UInt,
): String = pluralStringResource(id, chapters.toInt(), chapters.toInt())

@Composable
private fun Small(
    text: String,
    modifier: Modifier = Modifier,
) = Text(
    text = text,
    modifier = modifier,
    style = MaterialTheme.typography.labelSmall,
    color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
)

/** The word of the action of the strip; Try again says how many failed. */
@Composable
private fun BookDetailsAction.stripText(phase: BookDetailsPhase): String =
    when (this) {
        BookDetailsAction.PAUSE -> stringResource(R.string.book_details_books_downloads_pause_all)
        BookDetailsAction.RETRY -> {
            val failed = (phase as? BookDetailsPhase.Failed)?.chapters ?: 0u
            stringResource(R.string.book_details_books_downloads_retry_failed, failed.toInt())
        }
        else -> stringResource(R.string.book_details_books_downloads_resume_all)
    }
