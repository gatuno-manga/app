package com.gatuno.features.bookrequests.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookRequestItem
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.NoteIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookrequests.R
import com.gatuno.features.bookrequests.components.atoms.StatusBadge
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

private val Shape = RoundedCornerShape(GatunoRadius.lg)

/** `App/Molecule/Solicitação/Cartão`: a request and what was decided of it (`REQ-C3`). */
@Composable
internal fun RequestCard(
    request: BookRequestItem,
    onOpenUrl: (LinkTarget) -> Unit,
    modifier: Modifier = Modifier,
) {
    CardFrame(modifier) {
        Header(request)
        Address(request, onOpenUrl)
        Reasons(request)
        request.createdAtMillis?.let { RequestedOn(it, Modifier.padding(top = GatunoSpacing.xs)) }
    }
}

/** The card itself, which its skeleton has too. */
@Composable
internal fun CardFrame(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .background(LocalGatunoColors.current.secondary60, Shape)
                .border(1.dp, MaterialTheme.colorScheme.outline, Shape)
                .padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        content()
    }
}

/** The title and the status, read as one heading, so that a screen reader goes from card to card. */
@Composable
private fun Header(
    request: BookRequestItem,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth().semantics(mergeDescendants = true) { heading() },
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
    ) {
        Text(
            text = request.title,
            // By the baseline: the font has much room over its letters, which would put them under the badge.
            modifier = Modifier.weight(1f).alignByBaseline(),
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onSurface,
        )
        StatusBadge(request.status, Modifier.alignByBaseline())
    }
}

/** The address: a link only when the core says it can be opened, else plain text. */
@Composable
private fun Address(
    request: BookRequestItem,
    onOpenUrl: (LinkTarget) -> Unit,
    modifier: Modifier = Modifier,
) {
    val link = request.link
    if (link != null) {
        LinkRow(request.url, { onOpenUrl(link) }, modifier)
    } else {
        val scheme = MaterialTheme.colorScheme
        CardLine(
            icon = ListIcons.Source,
            text = request.url,
            look =
                LineLook(
                    MaterialTheme.typography.bodySmall,
                    scheme.onSurface,
                    LocalGatunoColors.current.textSecondary,
                ),
            modifier = modifier,
        )
    }
}

/** Why the user wants the book, and why it was refused. */
@Composable
private fun Reasons(
    request: BookRequestItem,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    val style = MaterialTheme.typography.bodySmall
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        request.reason?.let {
            CardLine(
                NoteIcons.Info,
                stringResource(R.string.book_requests_card_reason, it),
                LineLook(style, scheme.onSurface, LocalGatunoColors.current.textSecondary),
            )
        }
        request.rejectionMessage?.let {
            CardLine(
                NoteIcons.Alert,
                stringResource(R.string.book_requests_card_rejection, it),
                LineLook(style, scheme.onSurface, scheme.error),
            )
        }
    }
}

@Composable
private fun RequestedOn(
    millis: Long,
    modifier: Modifier = Modifier,
) {
    val locale = LocalConfiguration.current.locales[0]
    val date =
        remember(millis, locale) {
            val format = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale)
            format.format(Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()))
        }
    val quiet = LocalGatunoColors.current.textSecondary
    CardLine(
        icon = NoteIcons.Date,
        text = stringResource(R.string.book_requests_card_date, date),
        look = LineLook(MaterialTheme.typography.labelSmall, quiet, quiet),
        modifier = modifier,
    )
}
