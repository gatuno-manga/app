package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.triStateToggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsGroupPick
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.GroupPickMark
import com.gatuno.features.bookdetails.languageTitle

private val PickableMinHeight = 48.dp

/** What the heading of a group draws. */
@Immutable
internal data class ChapterGroup(
    val number: Double,
    val languages: List<String>,
)

/** The box of a heading while chapters are picked, and what a tap on the heading does. */
@Immutable
internal class GroupBox(
    val pick: BookDetailsGroupPick,
    val toggle: () -> Unit,
)

/**
 * The heading of `App/Molecule/Capítulo/Grupo`: the number and how many languages it has. A screen reader
 * hears a heading with the names of the languages; while chapters are picked it is also the checkbox of
 * the group, mixed when some are marked. [box] is null outside the selection.
 */
@Composable
internal fun ChapterGroupHeading(
    group: ChapterGroup,
    box: GroupBox?,
    modifier: Modifier = Modifier,
) {
    val said = headingTexts(group)
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .then(picking(box))
                .semantics(mergeDescendants = true) {
                    heading()
                    contentDescription = said.spoken
                }.padding(horizontal = GatunoSpacing.sm, vertical = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (box != null && box.pick != BookDetailsGroupPick.UNAVAILABLE) GroupPickMark(box.pick.state())
        Text(said.number, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
        Text(
            text = said.languages,
            style = MaterialTheme.typography.labelSmall,
            color = LocalGatunoColors.current.textSecondary,
        )
    }
}

/** "Chapter 12", "3 languages", and both with the names of the languages for a screen reader. */
private data class HeadingTexts(
    val number: String,
    val languages: String,
    val spoken: String,
)

@Composable
private fun headingTexts(group: ChapterGroup): HeadingTexts {
    val locale = LocalConfiguration.current.locales[0]
    val number = stringResource(R.string.book_details_books_chapter_label, chapterNumberText(group.number))
    val count = group.languages.size
    val languages = pluralStringResource(R.plurals.book_details_group_languages, count, count)
    val names = group.languages.joinToString { languageTitle(it, locale) }
    val spoken = stringResource(R.string.book_details_group_spoken, number, languages, names)
    return HeadingTexts(number, languages, spoken)
}

private fun picking(box: GroupBox?): Modifier =
    when {
        box == null -> Modifier
        box.pick == BookDetailsGroupPick.UNAVAILABLE -> Modifier.semantics { disabled() }
        else ->
            Modifier
                .heightIn(min = PickableMinHeight)
                .triStateToggleable(box.pick.state(), role = Role.Checkbox, onClick = box.toggle)
    }

private fun BookDetailsGroupPick.state(): ToggleableState =
    when (this) {
        BookDetailsGroupPick.PICKED -> ToggleableState.On
        BookDetailsGroupPick.MIXED -> ToggleableState.Indeterminate
        BookDetailsGroupPick.UNPICKED, BookDetailsGroupPick.UNAVAILABLE -> ToggleableState.Off
    }
