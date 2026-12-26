package com.gatuno.features.settings.components.templates

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.templates.SubPage
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.PanePlacement
import com.gatuno.designsystem.R as DesignR

/** The width of the column of a sub-page, side padding included. */
private val ColumnMaxWidth = 480.dp

/**
 * A page inside the about page, for the licences. It has no destination, so it takes the system back
 * itself, and in a pane, where the shell draws the bar, it has a back arrow of its own.
 */
@Composable
internal fun LicencePage(
    bar: SubPageBar,
    pane: PanePlacement,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    BackHandler { bar.onBack?.invoke() }
    // The title of a pane is announced when it appears: nothing else says that the page changed.
    SubPage(bar, pane, remember { SnackbarHostState() }, modifier.semantics { paneTitle = bar.title }) {
        Column {
            if (pane != PanePlacement.Page) PaneBar(bar)
            Box(Modifier.weight(1f)) { content() }
        }
    }
}

@Composable
private fun PaneBar(bar: SubPageBar) {
    Row(
        modifier = Modifier.padding(start = GatunoSpacing.sm, end = GatunoSpacing.x2l, top = GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AppIconButton(ShellIcons.Back, stringResource(DesignR.string.page_back), bar.onBack)
        Text(bar.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
    }
}

/** The scrolling column of a sub-page for a long content: only what is on the screen is composed. */
@Composable
internal fun LazySubPageColumn(
    modifier: Modifier = Modifier,
    content: LazyListScope.() -> Unit,
) {
    LazyColumn(
        modifier = modifier.widthIn(max = ColumnMaxWidth).fillMaxSize(),
        contentPadding = PaddingValues(GatunoSpacing.x2l),
        content = content,
    )
}
