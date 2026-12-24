package com.gatuno.app.shell

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.app.R
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.AppNavTab

/** The label and the icon of a tab destination, as the bar and the rail draw it. */
@Composable
internal fun tabOf(destination: Destination): AppNavTab =
    when (destination) {
        Destination.Home -> AppNavTab(stringResource(R.string.app_shell_tab_home), ShellIcons.Home)
        Destination.Library -> AppNavTab(stringResource(R.string.app_shell_tab_library), ShellIcons.Library)
        is Destination.Browse -> AppNavTab(stringResource(R.string.app_shell_tab_browse), ShellIcons.Browse)
        else -> error("Not a tab destination: $destination")
    }
