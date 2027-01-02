package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.features.bookdetails.R

/** "Language: all", or the one listed, which opens the choice. */
@Composable
internal fun LanguageButton(
    language: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val text =
        if (language == null) {
            stringResource(R.string.book_details_language_all)
        } else {
            stringResource(R.string.book_details_language_one, language)
        }
    AppOutlinedButton(ButtonLabel(text, ChapterIcons.Language), onClick, modifier)
}
