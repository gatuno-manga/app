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
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.Core
import com.gatuno.core.stream.appTheme
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice

/** The Compose theme choice of the saved one (`SET-C2`). */
internal fun themeChoiceOf(theme: AppTheme): ThemeChoice =
    when (theme) {
        AppTheme.SYSTEM -> ThemeChoice.System
        AppTheme.LIGHT -> ThemeChoice.Light
        AppTheme.DARK -> ThemeChoice.Dark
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

/** [GatunoTheme] for [choice], plus the status and navigation bar icons that suit it. */
@Composable
internal fun AppThemeHost(
    choice: ThemeChoice,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    SystemBarIcons(isLightTheme(choice, if (systemDark) SystemMode.Dark else SystemMode.Light))
    GatunoTheme(choice, systemDark, content)
}

/** Dark icons on a light theme, light icons on the others (`DESIGN.md`, "Status bar icon brightness"). */
@Composable
private fun SystemBarIcons(light: Boolean) {
    val view = LocalView.current
    if (view.isInEditMode) return
    SideEffect {
        val window = view.context.findActivity()?.window ?: return@SideEffect
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = light
            isAppearanceLightNavigationBars = light
        }
    }
}

private tailrec fun Context.findActivity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.findActivity()
        else -> null
    }
