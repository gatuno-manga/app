package com.gatuno.app.shell

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.Core
import com.gatuno.core.stream.appTheme
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.SystemBarBackgrounds

/** The Compose theme choice of the saved one (`SET-C2`). */
internal fun themeChoiceOf(theme: AppTheme): ThemeChoice =
    when (theme) {
        AppTheme.SYSTEM -> ThemeChoice.System
        AppTheme.LIGHT -> ThemeChoice.Light
        AppTheme.DARK -> ThemeChoice.Dark
        AppTheme.TRUE_DARK -> ThemeChoice.TrueDark
        AppTheme.DRACULA -> ThemeChoice.Dracula
        AppTheme.SLATE -> ThemeChoice.Slate
    }

/** The light or dark setting of the OS. */
internal enum class SystemMode { Light, Dark }

/** Whether [choice] is drawn light, so the system bars take dark icons; `System` follows [system]. */
internal fun isLightTheme(
    choice: ThemeChoice,
    system: SystemMode,
): Boolean =
    when (choice) {
        ThemeChoice.System -> system == SystemMode.Light
        ThemeChoice.Light -> true
        ThemeChoice.Dark, ThemeChoice.TrueDark, ThemeChoice.Dracula, ThemeChoice.Slate -> false
    }

/** Whether the bars take dark icons over [background], a colour a screen asked for. */
private fun isLight(background: Color): Boolean = background.luminance() > LIGHT_FROM

private const val LIGHT_FROM = 0.5f

/**
 * Applies the saved theme choice to the Compose theme: a changed choice re-themes the running app
 * without recreating the Activity. Nothing is drawn until the choice is known.
 */
@Composable
internal fun AppThemeHost(
    core: Core,
    content: @Composable () -> Unit,
) {
    val themes = remember(core) { core.preferences().appTheme() }
    val theme by themes.collectAsState(initial = null)
    theme?.let { AppThemeHost(themeChoiceOf(it), content) }
}

/**
 * [GatunoTheme] for [choice], plus the status and navigation bar icons that suit it, or that suit
 * the background a shown screen asks for with `SystemBarBackground` (the readers) or, for the status
 * bar alone, `StatusBarBackground` (the cover of a book).
 */
@Composable
internal fun AppThemeHost(
    choice: ThemeChoice,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val lightTheme = isLightTheme(choice, if (systemDark) SystemMode.Dark else SystemMode.Light)
    SystemBarIcons(lightTheme)
    GatunoTheme(choice, systemDark, content)
}

/**
 * Dark icons on a light background, light icons on the others (`DESIGN.md`, "Status bar icon
 * brightness"). The background is the one a shown screen asks for, else that of the app theme.
 */
@Composable
private fun SystemBarIcons(lightTheme: Boolean) {
    val view = LocalView.current
    if (view.isInEditMode) return
    val window = view.context.findActivity()?.window ?: return
    val lightStatus = SystemBarBackgrounds.of(window)?.let(::isLight) ?: lightTheme
    val lightNavigation = SystemBarBackgrounds.ofNavigation(window)?.let(::isLight) ?: lightTheme
    SideEffect {
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = lightStatus
            isAppearanceLightNavigationBars = lightNavigation
        }
    }
}

private tailrec fun Context.findActivity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.findActivity()
        else -> null
    }
