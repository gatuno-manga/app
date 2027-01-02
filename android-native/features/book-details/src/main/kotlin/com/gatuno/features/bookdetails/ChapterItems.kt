package com.gatuno.features.bookdetails

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsGroup
import com.gatuno.core.ffi.BookDetailsGroupPick
import com.gatuno.core.ffi.BookDetailsLanguage
import com.gatuno.core.ids.ChapterId
import com.gatuno.features.bookdetails.components.molecules.ChapterGroup

/** Where a row stands: on its own, or in a group, which ends after its [GroupedLast] row. */
internal enum class RowPlace { Plain, Grouped, GroupedLast }

/** One item of the list of chapters: a row, or the heading over the rows of a group. */
@Immutable
internal sealed interface ChapterItem {
    val key: String

    data class Heading(
        val group: ChapterGroup,
        /** The first chapter of the group, which names it to the object. */
        val first: ChapterId,
        val pick: BookDetailsGroupPick,
    ) : ChapterItem {
        override val key: String get() = "group:${first.value}"
    }

    data class Row(
        val chapter: BookDetailsChapter,
        val place: RowPlace,
    ) : ChapterItem {
        override val key: String get() = chapter.chapterId.value
    }
}

/** The items of [chapters], in their order: the core says which of them are a group. */
internal fun chapterItems(chapters: List<BookDetailsChapter>): List<ChapterItem> =
    buildList {
        chapters.forEachIndexed { at, chapter ->
            val group = chapter.group
            if (group is BookDetailsGroup.Head) {
                val heading = ChapterGroup(chapter.index, group.languages)
                add(ChapterItem.Heading(heading, chapter.chapterId, group.pick))
            }
            val place =
                when {
                    group == BookDetailsGroup.Single -> RowPlace.Plain
                    chapters.getOrNull(at + 1)?.group == BookDetailsGroup.Member -> RowPlace.Grouped
                    else -> RowPlace.GroupedLast
                }
            add(ChapterItem.Row(chapter, place))
        }
    }

/** The languages offered, and the one listed; null for every one. */
@Immutable
internal data class LanguageChoices(
    val languages: List<BookDetailsLanguage>,
    val chosen: String?,
)
