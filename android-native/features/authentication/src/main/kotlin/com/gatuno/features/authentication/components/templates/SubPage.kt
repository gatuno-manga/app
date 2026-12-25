package com.gatuno.features.authentication.components.templates

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.PanePlacement
import com.gatuno.features.authentication.R
import com.gatuno.features.authentication.components.molecules.Notices

/** The content column is 480 dp at most, side padding included, as the form of sign-in. */
private val ColumnMaxWidth = 480.dp

/** The title of a sub-page, the heading it has in a pane, and its back arrow; null draws none. */
@Immutable
internal class SubPageBar(
    val title: String,
    val paneHeading: String?,
    val onBack: (() -> Unit)?,
)

/**
 * A sub-page of the settings (#410): with its own top bar as a [PanePlacement.Page], and with a
 * heading in the detail pane, where the shell draws the bar. From medium up the content sits in a
 * bordered card. [notices] show under the content and not over it, because they often say what to do
 * with the last buttons. Everything stays above the keyboard.
 */
@Composable
internal fun SubPage(
    bar: SubPageBar,
    pane: PanePlacement,
    notices: SnackbarHostState,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val side = WindowInsets.safeDrawing.only(WindowInsetsSides.End)
    Column(modifier.fillMaxSize()) {
        if (pane == PanePlacement.Page) {
            val back = bar.onBack?.let { BackAction(stringResource(R.string.authentication_auth_back), it) }
            AppTopBar(bar.title, Modifier.windowInsetsPadding(side), back)
        }
        Column(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .windowInsetsPadding(side)
                .aboveKeyboard()
                .card(),
        ) {
            if (pane != PanePlacement.Page && !typingInShortWindow()) bar.paneHeading?.let { PaneHeading(it) }
            Box(Modifier.weight(1f).fillMaxWidth(), content = content)
            Notices(notices, Modifier.align(Alignment.CenterHorizontally))
        }
    }
}

/**
 * Below this height the heading of the pane is one line, because with a large font it would take the
 * room of the content, and it gives way to the keyboard, which leaves room for one field.
 */
private val ShortWindow = 480.dp

@Composable
private fun inShortWindow(): Boolean = LocalWindowInfo.current.containerDpSize.height < ShortWindow

@Composable
private fun typingInShortWindow(): Boolean = inShortWindow() && WindowInsets.ime.getBottom(LocalDensity.current) > 0

/**
 * Room for the keyboard and the gesture bar. The shell can have its own bar under the page, so the
 * page gives up only what they cover of it, not their whole height.
 */
@Composable
private fun Modifier.aboveKeyboard(): Modifier {
    var under by remember { mutableIntStateOf(0) }
    val covered = WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)
    return onPlaced { page ->
        val window = page.findRootCoordinates()
        under = window.size.height - window.localPositionOf(page).y.toInt() - page.size.height
    }.windowInsetsPadding(covered.exclude(WindowInsets(bottom = under)))
}

/** The bordered card of the page from medium up; a phone has no room for one. */
@Composable
private fun Modifier.card(): Modifier {
    val wide = LocalWindowInfo.current.containerDpSize.width >= GatunoSizes.breakpointMedium
    if (!wide) return this
    val shape = RoundedCornerShape(topStart = GatunoRadius.xl, topEnd = GatunoRadius.xl)
    return padding(horizontal = GatunoSpacing.lg).border(1.dp, MaterialTheme.colorScheme.outline, shape)
}

@Composable
private fun PaneHeading(text: String) {
    Text(
        text = text,
        modifier =
            Modifier
                .padding(start = GatunoSpacing.x2l, end = GatunoSpacing.x2l, top = GatunoSpacing.x2l)
                .semantics { heading() },
        overflow = TextOverflow.Ellipsis,
        maxLines = if (inShortWindow()) 1 else Int.MAX_VALUE,
        style = MaterialTheme.typography.titleLarge,
    )
}

/** The scrolling column of a sub-page, start-aligned at the top. [parts] is told the height left. */
@Composable
internal fun SubPageColumn(
    parts: FormParts,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(
        modifier
            .fillMaxSize()
            .onSizeChanged { parts.viewportHeight = it.height }
            .verticalScroll(rememberScrollState()),
    ) {
        Column(
            modifier =
                Modifier
                    .widthIn(max = ColumnMaxWidth)
                    .fillMaxWidth()
                    .padding(GatunoSpacing.x2l),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
            content = content,
        )
    }
}

/** The middle of a sub-page. */
@Composable
internal fun SubPageCentre(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center, content = content)
}
