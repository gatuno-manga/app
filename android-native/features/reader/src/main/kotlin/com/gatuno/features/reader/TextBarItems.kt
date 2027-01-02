package com.gatuno.features.reader

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.components.ListIcons

// What the overlay bars have for a text chapter alone.

/** The title of [chapter] for the top bar; a text chapter says how much was read before it. */
@Composable
internal fun chapterLine(
    chapter: ReaderChapter,
    position: PagePosition?,
): String {
    val fallback = stringResource(R.string.reader_reading_chapter_number, chapterNumberText(chapter.number))
    val name = chapter.title?.takeIf { it.isNotBlank() } ?: fallback
    if (position == null || chapter.contentType != ReaderContentType.TEXT) return name
    return stringResource(R.string.reader_reading_chapter_percent, position.percent, name)
}

/** The one button that opens the settings sheet of the text reader (`READ-C10`, `READ-C11`). */
@Composable
internal fun SettingsItem(onClick: () -> Unit) {
    val label = stringResource(R.string.reader_reading_settings_action)
    BarItem(ListIcons.Settings, BarLabel(label, label), MaterialTheme.colorScheme.onBackground, onClick)
}
