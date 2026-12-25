package com.gatuno.features.browse.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseFilterOption
import com.gatuno.core.ffi.BrowseTagPick
import com.gatuno.features.browse.R
import com.gatuno.features.browse.components.atoms.ChipTone
import com.gatuno.features.browse.components.atoms.TagChip
import com.gatuno.features.browse.components.atoms.TagChipLook

/** A tag of the filter sheet, in the state the draft has it. */
@Composable
internal fun TagOption(
    tag: BrowseFilterOption,
    groups: FilterGroups,
) {
    val pick =
        when (tag.labelId) {
            in groups.included -> BrowseTagPick.INCLUDED
            in groups.excluded -> BrowseTagPick.EXCLUDED
            else -> BrowseTagPick.OFF
        }
    TagChip(tag.name, lookOf(pick), onClick = { groups.edit(BrowseFilterEdit.Tag(tag.labelId, pick.next())) })
}

/** A tap takes a tag from off to included, to excluded and back to off. */
private fun BrowseTagPick.next(): BrowseTagPick =
    when (this) {
        BrowseTagPick.OFF -> BrowseTagPick.INCLUDED
        BrowseTagPick.INCLUDED -> BrowseTagPick.EXCLUDED
        BrowseTagPick.EXCLUDED -> BrowseTagPick.OFF
    }

@Composable
private fun lookOf(pick: BrowseTagPick): TagChipLook =
    when (pick) {
        BrowseTagPick.OFF ->
            TagChipLook(
                ChipTone.Neutral,
                stringResource(R.string.browse_books_tag_off),
                stringResource(R.string.browse_books_tag_include_action),
            )
        BrowseTagPick.INCLUDED ->
            TagChipLook(
                ChipTone.Type,
                stringResource(R.string.browse_books_tag_included),
                stringResource(R.string.browse_books_tag_exclude_action),
            )
        BrowseTagPick.EXCLUDED ->
            TagChipLook(
                ChipTone.Excluded,
                stringResource(R.string.browse_books_tag_excluded),
                stringResource(R.string.browse_books_tag_off_action),
            )
    }
