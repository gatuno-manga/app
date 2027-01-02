package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.BookDetailsLanguage
import com.gatuno.designsystem.components.molecules.AppRadioRow
import com.gatuno.designsystem.components.organisms.AppBottomSheet
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.LanguageChoices
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA
import com.gatuno.features.bookdetails.languageTitle
import java.util.Locale

/**
 * `App/Organism/Livro/Folha de idioma`: every language of the book, or one of them with its
 * chapters. A choice slides the sheet away first.
 */
@Composable
internal fun LanguageSheet(
    choices: LanguageChoices,
    onChoose: (String?) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val name = stringResource(R.string.book_details_language_sheet_title)
    AppBottomSheet(name, onClose, modifier) { close ->
        val choose = { code: String? ->
            close {
                onClose()
                onChoose(code)
            }
        }
        Column(
            Modifier
                .verticalScroll(rememberScrollState())
                .padding(horizontal = GatunoSpacing.x2l)
                .padding(bottom = GatunoSpacing.lg),
        ) {
            Head(name)
            Rows(choices, choose)
        }
    }
}

@Composable
private fun Rows(
    choices: LanguageChoices,
    onChoose: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val locale = LocalConfiguration.current.locales[0]
    Column(modifier.selectableGroup()) {
        val every = stringResource(R.string.book_details_language_every)
        AppRadioRow(every, choices.chosen == null, { onChoose(null) })
        choices.languages.forEach { language ->
            val label = optionLabel(language, locale)
            AppRadioRow(label, choices.chosen == language.code, { onChoose(language.code) })
        }
    }
}

/** "English · 84 chapters", or the name alone when the server does not count them. */
@Composable
private fun optionLabel(
    language: BookDetailsLanguage,
    locale: Locale,
): String {
    val title = languageTitle(language.code, locale)
    val chapters = language.chapters?.toInt() ?: return title
    return pluralStringResource(R.plurals.book_details_language_option, chapters, title, chapters)
}

@Composable
private fun Head(
    name: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.md),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        Text(name, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        Text(
            text = stringResource(R.string.book_details_language_sheet_subtitle),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
        )
    }
}
