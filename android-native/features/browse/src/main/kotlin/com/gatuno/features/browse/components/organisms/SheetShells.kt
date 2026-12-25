package com.gatuno.features.browse.components.organisms

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.slideInHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import kotlinx.coroutines.launch

private val HandleSize = DpSize(40.dp, 4.dp)
private val SideSheetWidth = 360.dp
private const val SCRIM_ALPHA = 0.6f

/** `color/context-menu-bg` as glass has a blur in Figma; without one it is drawn opaque, so the text is legible. */
@Composable
private fun sheetColor(): Color =
    LocalGatunoColors.current.contextMenuBg.compositeOver(MaterialTheme.colorScheme.background)

/**
 * A modal bottom sheet named [name], the window wide and at most 640 dp. A swipe, the scrim and
 * back end in [onClose]. [content] gets an action that slides the sheet away and then calls what it
 * is given; when the slide is caught by a finger the sheet stays, and nothing is called.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun BottomSheet(
    name: String,
    onClose: () -> Unit,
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
        modifier = Modifier.underTheStatusBar().semantics { paneTitle = name },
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

/** The grabber of the frames; the sheet gives it its actions for a screen reader. */
@Composable
private fun Handle() {
    val shape = RoundedCornerShape(GatunoRadius.pill)
    Box(
        Modifier
            .padding(top = GatunoSpacing.md, bottom = GatunoSpacing.xs)
            .size(HandleSize)
            .background(LocalGatunoColors.current.textMuted, shape),
    )
}

/** Full height is 24 dp under the status bar, so that the page still shows over the sheet. */
@Composable
private fun Modifier.underTheStatusBar(): Modifier =
    windowInsetsPadding(WindowInsets.statusBars).padding(top = GatunoSpacing.x2l)

/**
 * The modal side sheet of a wide window (DESIGN.md, "Sheets on wide screens"): 360 dp at the end
 * edge, in a window of its own, so back and the scrim close it and a screen reader stays in it.
 */
@Composable
internal fun SideSheet(
    name: String,
    onClose: () -> Unit,
    content: @Composable () -> Unit,
) {
    val properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)
    Dialog(onClose, properties) {
        DialogBars()
        Box(Modifier.fillMaxSize()) {
            Scrim(onClose)
            val entering = remember { MutableTransitionState(false).apply { targetState = true } }
            AnimatedVisibility(
                visibleState = entering,
                modifier = Modifier.align(Alignment.CenterEnd),
                enter = slideInHorizontally { it },
            ) {
                SidePanel(name, content)
            }
        }
    }
}

@Composable
private fun Scrim(onClose: () -> Unit) {
    Box(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background.copy(alpha = SCRIM_ALPHA))
            // Before the click, to clear it too: a screen reader has back and the close action.
            .clearAndSetSemantics {}
            .clickable(remember { MutableInteractionSource() }, indication = null, onClick = onClose),
    )
}

@Composable
private fun SidePanel(
    name: String,
    content: @Composable () -> Unit,
) {
    val sides = WindowInsetsSides.Vertical + WindowInsetsSides.End
    Surface(
        modifier = Modifier.fillMaxHeight().semantics { paneTitle = name },
        shape = RoundedCornerShape(topStart = GatunoRadius.xl, bottomStart = GatunoRadius.xl),
        color = sheetColor(),
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Box(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(sides)).width(SideSheetWidth)) { content() }
    }
}

/** The window of the sheet draws its own scrim, and its bars follow the theme as those of the app do. */
@Composable
private fun DialogBars() {
    val view = LocalView.current
    val light = MaterialTheme.colorScheme.background.luminance() > LIGHT_FROM
    SideEffect {
        val window = (view.parent as? DialogWindowProvider)?.window ?: return@SideEffect
        window.setDimAmount(0f)
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = light
            isAppearanceLightNavigationBars = light
        }
    }
}

private const val LIGHT_FROM = 0.5f
