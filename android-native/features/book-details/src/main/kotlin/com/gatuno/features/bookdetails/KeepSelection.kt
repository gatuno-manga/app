package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.snapshotFlow
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsPick
import com.gatuno.core.ffi.BookDetailsSelection
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ids.ChapterId
import com.gatuno.core.ids.UserId

/**
 * The chapters picked, and by whom, as they are saved with the screen. The selection itself is state of the
 * book details object; this is what gives it back to the object that follows a process death.
 */
private data class SavedSelection(
    val owner: UserId?,
    val chapters: List<ChapterId>,
)

/**
 * What to save once the [listed] chapters say which are picked: a chapter saved [before] that is not listed
 * now, as one of a page that is not loaded again yet, stays.
 */
private fun kept(
    before: List<ChapterId>,
    listed: List<BookDetailsChapter>,
): List<ChapterId> {
    val loaded = listed.mapTo(HashSet()) { it.chapterId }
    val picked = listed.filter { it.pick == BookDetailsPick.PICKED }.map { it.chapterId }
    return before.filterNot(loaded::contains) + picked
}

/** As strings: the owner, empty for a guest, and then the chapters. */
private val SelectionSaver =
    Saver<MutableState<SavedSelection?>, ArrayList<String>>(
        save = { state ->
            state.value?.let { saved ->
                ArrayList<String>(saved.chapters.size + 1).apply {
                    add(saved.owner?.value.orEmpty())
                    saved.chapters.forEach { add(it.value) }
                }
            }
        },
        restore = { strings ->
            val owner = strings.first().takeIf(String::isNotEmpty)?.let(::UserId)
            mutableStateOf(SavedSelection(owner, strings.drop(1).map(::ChapterId)))
        },
    )

/**
 * Saves the selection as the object shows it, and gives it back to an object that has none the first time
 * it is seen loaded. The object takes it only from the user it was saved by.
 */
@Suppress("StateParam") // Read in the effect.
@Composable
internal fun KeepSelection(
    shown: State<ShownDetails>,
    send: (BookDetailsCommand) -> Unit,
) {
    val saved = rememberSaveable(saver = SelectionSaver) { mutableStateOf<SavedSelection?>(null) }
    LaunchedEffect(shown, send) {
        var seen = false
        snapshotFlow { shown.value.listedAndSelection() }.collect { now ->
            val (chapters, selection) = now ?: return@collect
            val before = saved.value
            val givesBack = !seen && selection == null && before != null
            seen = true
            when {
                givesBack -> send(BookDetailsCommand.RestoreSelection(before.owner, before.chapters))
                selection == null -> saved.value = null
                else ->
                    send(
                        BookDetailsCommand.ReadSelectionOwner { owner ->
                            saved.value = SavedSelection(owner, kept(before?.chapters.orEmpty(), chapters))
                        },
                    )
            }
        }
    }
}

private fun ShownDetails.listedAndSelection(): Pair<List<BookDetailsChapter>, BookDetailsSelection?>? {
    val content = (state as? BookDetailsState.Loaded)?.content ?: return null
    return content.chapters to downloads.book.selection
}
