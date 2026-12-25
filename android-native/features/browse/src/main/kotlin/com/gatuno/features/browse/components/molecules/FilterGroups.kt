package com.gatuno.features.browse.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import com.gatuno.core.ffi.BrowseFilterDraft
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseLogic
import com.gatuno.core.ffi.BrowseYearOperator
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.browse.R
import com.gatuno.features.browse.TypedText
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.atoms.CompactField
import com.gatuno.features.browse.components.atoms.CompactFieldOptions
import com.gatuno.features.browse.components.atoms.SelectField
import com.gatuno.features.browse.components.atoms.SelectOptions
import com.gatuno.features.browse.text
import com.gatuno.features.browse.yearText

/** From this font scale on the year and its comparison take a line each. */
private const val STACKED_FROM = 1.5f

private val Operators =
    listOf(
        BrowseYearOperator.BEFORE,
        BrowseYearOperator.BEFORE_OR_EQUAL,
        BrowseYearOperator.AFTER,
        BrowseYearOperator.AFTER_OR_EQUAL,
        BrowseYearOperator.EQUAL,
    )
private val Logics = listOf(BrowseLogic.ANY, BrowseLogic.ALL)

/** The name of a group of the filter sheet. */
@Composable
internal fun GroupTitle(
    title: Int,
    modifier: Modifier = Modifier,
) {
    Text(
        text = stringResource(title),
        modifier = modifier.semantics { heading() },
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

/** The year and how a book's year compares to it. */
@Composable
internal fun YearFilter(
    draft: BrowseFilterDraft,
    typed: TypedText,
    onEdit: (BrowseFilterEdit) -> Unit,
    modifier: Modifier = Modifier,
) {
    val operator: @Composable (Modifier) -> Unit = { OperatorSelect(draft.yearOperator, onEdit, it) }
    val year: @Composable (Modifier) -> Unit = { YearField(typed, onEdit, it) }
    if (LocalDensity.current.fontScale >= STACKED_FROM) {
        Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
            operator(Modifier.fillMaxWidth())
            year(Modifier.fillMaxWidth())
        }
    } else {
        Row(
            modifier = modifier,
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            operator(Modifier.weight(1f))
            year(Modifier.weight(1f))
        }
    }
}

@Composable
private fun OperatorSelect(
    current: BrowseYearOperator,
    onEdit: (BrowseFilterEdit) -> Unit,
    modifier: Modifier = Modifier,
) {
    val texts = Operators.map { stringResource(it.text) }
    SelectField(
        options = SelectOptions(stringResource(R.string.browse_books_year_operator), texts, Operators.indexOf(current)),
        onSelect = { onEdit(BrowseFilterEdit.YearOperator(Operators[it])) },
        modifier = modifier,
    )
}

/** Takes only what the core takes for a year, so that no text on screen is silently no filter. */
@Composable
private fun YearField(
    typed: TypedText,
    onEdit: (BrowseFilterEdit) -> Unit,
    modifier: Modifier = Modifier,
) {
    CompactField(
        value = typed.value,
        onValueChange = {
            val year = yearText(it)
            val changed = year.text != typed.value.text
            typed.value = year
            if (changed) onEdit(BrowseFilterEdit.Year(year.text.toUIntOrNull()))
        },
        options =
            CompactFieldOptions(
                label = stringResource(R.string.browse_books_publication_year),
                hint = stringResource(R.string.browse_books_year_hint),
                keyboardType = KeyboardType.Number,
            ),
        modifier = modifier,
    )
}

/** The field that narrows the options of a group; its hint is its name. */
@Composable
internal fun OptionsSearch(
    hint: Int,
    typed: TypedText,
    modifier: Modifier = Modifier,
) {
    CompactField(
        value = typed.value,
        onValueChange = { typed.value = it },
        options =
            CompactFieldOptions(
                label = stringResource(hint),
                hint = stringResource(hint),
                leadingIcon = BrowseIcons.Search,
                clearLabel = stringResource(R.string.browse_books_filter_text_clear),
            ),
        modifier = modifier.fillMaxWidth(),
    )
}

/** Chips in rows, as many as fit in each. */
@Composable
internal fun ChipRows(
    modifier: Modifier = Modifier,
    chips: @Composable () -> Unit,
) {
    FlowRow(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) { chips() }
}

/** The texts of a logic choice: its accessible name, and what [BrowseLogic.ANY] and [BrowseLogic.ALL] say. */
internal class LogicTexts(
    val label: Int,
    val any: Int,
    val all: Int,
)

/** How the chosen options of a group combine. */
@Composable
internal fun LogicSelect(
    current: BrowseLogic,
    texts: LogicTexts,
    onSelect: (BrowseLogic) -> Unit,
    modifier: Modifier = Modifier,
) {
    val choices = listOf(stringResource(texts.any), stringResource(texts.all))
    SelectField(
        options = SelectOptions(stringResource(texts.label), choices, Logics.indexOf(current)),
        onSelect = { onSelect(Logics[it]) },
        modifier = modifier.fillMaxWidth(),
    )
}

/** The options are loading. */
@Composable
internal fun OptionsLoading(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { LoadingIndicator(LoadingSize.Medium) }
}

/** The options were not loaded, and [onRetry] asks again. */
@Composable
internal fun OptionsFailed(
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier) {
        BooksNote(stringResource(R.string.browse_books_filter_load_error))
        val retry = ButtonLabel(stringResource(R.string.browse_books_filter_retry))
        // In line with the message: the padding of a text button is part of its target.
        AppTextButton(retry, onRetry, Modifier.offset(x = -GatunoSpacing.md), AppTextButtonTone.Primary)
    }
}
