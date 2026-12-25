package com.gatuno.features.reader

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderDocumentFormat
import com.gatuno.designsystem.components.molecules.DocumentPlaceholderView
import com.gatuno.designsystem.R as DesignR

/**
 * What the frame shows for a document chapter (`READ-G1`, `READ-G7`, `DOWN-G7`): a message that
 * PDF and EPUB are not supported yet, the format and Back. It opens no file and starts no Rust
 * object, so it is the same online, offline, downloaded or not.
 */
@Composable
internal fun DocumentPlaceholder(
    chapter: ReaderChapter,
    onBack: () -> Unit,
) {
    val format =
        when ((chapter.body as? ReaderBody.Document)?.format) {
            ReaderDocumentFormat.PDF -> "PDF"
            ReaderDocumentFormat.EPUB -> "EPUB"
            null -> stringResource(R.string.reader_reading_deferred_document_format_unknown)
        }
    DocumentPlaceholderView(
        message = stringResource(R.string.reader_reading_deferred_document_message),
        detail = stringResource(R.string.reader_reading_deferred_document_format, format),
        actionLabel = stringResource(DesignR.string.error_back),
        onAction = onBack,
        modifier = Modifier.clearOfSystemBars(),
    )
}
