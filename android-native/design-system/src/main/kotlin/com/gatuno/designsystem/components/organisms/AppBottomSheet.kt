package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import kotlinx.coroutines.launch

private val HandleSize = DpSize(40.dp, 4.dp)

/** `color/context-menu-bg` as glass has a blur in Figma; without one it is drawn opaque, so the text is legible. */
@Composable
fun sheetColor(): Color = LocalGatunoColors.current.contextMenuBg.compositeOver(MaterialTheme.colorScheme.background)

/**
 * A modal bottom sheet named [name], the window wide and at most 640 dp. A swipe, the scrim and
 * back end in [onClose]. [content] gets an action that slides the sheet away and then calls what it
 * is given; when the slide is caught by a finger the sheet stays, and nothing is called.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppBottomSheet(
    name: String,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable (close: (then: () -> Unit) -> Unit) -> Unit,
) {
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    val close: (() -> Unit) -> Unit = { then ->
        scope.launch {
            sheet.hide()
            then()
        }
    }
    ModalBottomSheet(
        onDismissRequest = onClose,
        modifier = modifier.underTheStatusBar().semantics { paneTitle = name },
        sheetState = sheet,
        shape = RoundedCornerShape(topStart = GatunoRadius.xl, topEnd = GatunoRadius.xl),
        containerColor = sheetColor(),
        contentColor = MaterialTheme.colorScheme.onSurface,
        scrimColor = LocalGatunoColors.current.overlay,
        dragHandle = { Handle() },
        contentWindowInsets = { WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom) },
    ) {
        content(close)
    }
}

/** The grabber of the frames; the sheet gives it its actions, and a tap closes it, so it is named for that. */
@Composable
private fun Handle() {
    val close = stringResource(R.string.common_close)
    val shape = RoundedCornerShape(GatunoRadius.pill)
    Box(
        Modifier
            .padding(top = GatunoSpacing.md, bottom = GatunoSpacing.xs)
            .size(HandleSize)
            .background(LocalGatunoColors.current.textMuted, shape)
            .semantics { contentDescription = close },
    )
}

/** Full height is 24 dp under the status bar, so that the page still shows over the sheet. */
@Composable
private fun Modifier.underTheStatusBar(): Modifier =
    windowInsetsPadding(WindowInsets.statusBars).padding(top = GatunoSpacing.x2l)
