package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.DownloadsRoom
import com.gatuno.core.ffi.DownloadsSpace
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.download.sizeText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.library.R
import com.gatuno.features.library.SpaceLine
import com.gatuno.features.library.components.atoms.PartDot
import com.gatuno.features.library.components.atoms.SmallText
import com.gatuno.features.library.components.atoms.SpaceBar
import com.gatuno.features.library.components.atoms.SpacePart
import com.gatuno.features.library.components.atoms.SpaceParts
import com.gatuno.features.library.components.atoms.partColors
import com.gatuno.features.library.titleText

private val WarningSize = 14.dp

/** What the downloads take, what is free, and which books take the most. */
@Composable
internal fun SpaceCard(
    line: SpaceLine,
    modifier: Modifier = Modifier,
) {
    val space = line.space
    CardFrame(modifier) {
        Text(
            text = stringResource(R.string.library_space_used, sizeText(space.usedBytes)),
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        space.freeBytes?.let { FreeLine(it, space.room) }
        val parts = space.parts()
        SpaceBar(parts, Modifier.padding(vertical = GatunoSpacing.xs))
        Legend(parts)
    }
}

@Composable
private fun FreeLine(
    bytes: ULong,
    room: DownloadsRoom,
) {
    if (room == DownloadsRoom.ENOUGH) {
        SmallText(stringResource(R.string.library_space_free, sizeText(bytes)))
        return
    }
    Row(
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(DownloadActionIcons.Warning, null, Modifier.size(WarningSize), MaterialTheme.colorScheme.error)
        Text(
            text = stringResource(R.string.library_space_low, sizeText(bytes)),
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

/** The parts of the space in use, the largest book first, of all that is in use or free. */
@Composable
private fun DownloadsSpace.parts(): SpaceParts {
    val colors = partColors()
    val whole = (usedBytes + (freeBytes ?: 0uL)).toFloat().coerceAtLeast(1f)
    val named =
        largest.zip(colors) { book, color ->
            val name = stringResource(R.string.library_portion, titleText(book.title), sizeText(book.bytes))
            SpacePart(name, book.bytes.toFloat() / whole, color)
        }
    val rest =
        others?.let {
            val books = it.books.toInt()
            val name = pluralStringResource(R.plurals.library_space_others, books, books, sizeText(it.bytes))
            SpacePart(name, it.bytes.toFloat() / whole, colors.last())
        }
    return SpaceParts(named + listOfNotNull(rest))
}

@Composable
private fun Legend(
    parts: SpaceParts,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        parts.all.forEach { part ->
            Row(
                horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PartDot(part.color)
                SmallText(part.name, maxLines = 1)
            }
        }
    }
}
