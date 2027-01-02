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
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import com.gatuno.designsystem.components.organisms.sheetColor
import com.gatuno.designsystem.theme.GatunoRadius

private val SideSheetWidth = 360.dp
private const val SCRIM_ALPHA = 0.6f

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

// Hidden from a screen reader on purpose (clearAndSetSemantics): back and the close action are its way.
@Suppress("missing-semantics/error")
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
    // A panel over the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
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
