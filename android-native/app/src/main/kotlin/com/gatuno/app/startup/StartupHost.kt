package com.gatuno.app.startup

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import com.gatuno.core.ffi.Core
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import kotlinx.coroutines.launch

/**
 * What the Activity draws at start (#564): nothing while the accessor has not answered (the
 * system splash is still on screen), then [app] over the `Core`, or the init-error screen.
 *
 * The init-error screen has no `Core` and so no saved theme: it follows the system's.
 */
@Composable
internal fun StartupHost(
    startup: Startup,
    modifier: Modifier = Modifier,
    app: @Composable (Core) -> Unit,
) {
    LaunchedEffect(startup) { startup.begin() }
    val scope = rememberCoroutineScope()
    when (val state = startup.state) {
        is StartupState.Starting -> Unit
        is StartupState.Ready -> app(state.core)
        is StartupState.Failed ->
            GatunoTheme(ThemeChoice.System) {
                InitErrorScreen(
                    state = state,
                    notice = startup.notice,
                    actions =
                        InitErrorActions(
                            onExportLogs = { scope.launch { startup.exportLogs() } },
                            onRetry = { scope.launch { startup.retry() } },
                            onClearData = startup::clearData,
                        ),
                    modifier = modifier,
                )
            }
    }
}
