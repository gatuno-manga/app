package com.gatuno.features.reader

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import kotlinx.coroutines.channels.SendChannel

/** Whether the chapter is shown past its start. A document and a text with no document have no place. */
private fun ReaderChapter.opensPastStart(): Boolean =
    when (val held = body) {
        is ReaderBody.Text -> held.start.block > 0u || held.start.thousandths > 0u
        else -> contentType == ReaderContentType.IMAGE && startPage > 0u
    }

/**
 * Says once that the chapter goes on where it was left, and offers its start (#1020). [whereLeft]
 * says that the destination named no page, so that the place is the kept one. That it was looked at
 * is saved, so a rotation, a process death and Back from the next chapter say nothing. The message
 * stays as long as Android keeps one with an action, and [starts] is told when the action is taken.
 */
@Composable
internal fun ResumeNotice(
    chapter: ReaderChapter,
    whereLeft: Boolean,
    host: SnackbarHostState,
    starts: SendChannel<Unit>,
) {
    var looked by rememberSaveable(chapter.chapterId.value) { mutableStateOf(false) }
    val message = stringResource(R.string.reader_reading_resumed)
    val action = stringResource(R.string.reader_reading_go_to_start)
    LaunchedEffect(Unit) {
        if (looked) return@LaunchedEffect
        looked = true
        if (!whereLeft || !chapter.opensPastStart()) return@LaunchedEffect
        val answer = host.showSnackbar(message, action, duration = SnackbarDuration.Long)
        if (answer == SnackbarResult.ActionPerformed) starts.trySend(Unit)
    }
}
