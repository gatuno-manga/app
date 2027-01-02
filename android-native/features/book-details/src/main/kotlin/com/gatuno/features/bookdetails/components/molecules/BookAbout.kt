package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.BookTexts
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.BookTag
import com.gatuno.features.bookdetails.components.atoms.TagTone

private val TagSkeletons = listOf(84.dp, 58.dp, 60.dp, 110.dp)
private val TagSkeletonHeight = 31.dp
private const val SYNOPSIS_LINES = 4

/**
 * `App/Molecule/Livro/Sobre`: the sensitive content, then the tags, and the synopsis. The tags are
 * said as one item, which tells the two kinds apart in words as the colour does for the eye.
 */
@Composable
internal fun BookAbout(
    book: BookTexts,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        if (book.hasTags) {
            val spoken = book.spokenTags()
            Tags(Modifier.clearAndSetSemantics { contentDescription = spoken }) {
                book.sensitive.forEach { BookTag(it, tone = TagTone.Sensitive) }
                book.tags.forEach { BookTag(it) }
            }
        }
        if (book.synopsis != null) {
            Text(
                text = book.synopsis,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurface,
            )
        }
    }
}

/** Whether there is anything to say about the book. */
internal val BookTexts.hasAbout: Boolean get() = hasTags || synopsis != null

private val BookTexts.hasTags: Boolean get() = sensitive.isNotEmpty() || tags.isNotEmpty()

@Composable
private fun BookTexts.spokenTags(): String =
    listOf(R.string.book_details_sensitive_content to sensitive, R.string.book_details_tags to tags)
        .filter { (_, names) -> names.isNotEmpty() }
        .map { (label, names) -> stringResource(label, names.joinToString()) }
        .joinToString(". ")

@Composable
private fun Tags(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) { content() }
}

@Composable
internal fun BookAboutSkeleton(modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        Tags {
            TagSkeletons.forEach {
                SkeletonBlock(it, TagSkeletonHeight, Modifier.clip(RoundedCornerShape(GatunoRadius.md)))
            }
        }
        Column { repeat(SYNOPSIS_LINES) { SkeletonTextLine(Modifier.fillMaxWidth()) } }
    }
}
