package com.gatuno.app.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.OfflineBanner
import com.gatuno.designsystem.components.organisms.AppBottomNavigationBar
import com.gatuno.featureapi.window.NavigationBarClaims
import com.gatuno.featureapi.window.activity

/**
 * The tab area over the banner and the bottom bar. A screen with actions of its own there takes the bar off
 * (`HideNavigationBar`); the banner then keeps clear of the gesture area, which the bar did for it. With
 * neither, what [area] says over its foot does.
 */
@Composable
internal fun PhoneTabs(
    tabs: AppNavState,
    banner: ShellBanner,
    onSelect: (Int) -> Unit,
    area: @Composable (foot: WindowInsets) -> Unit,
) {
    val window = LocalContext.current.activity()?.window
    val bar = window == null || !NavigationBarClaims.hidden(window)
    val underBanner = !bar && banner.visibility == BannerVisibility.Visible
    val gestures = WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)
    Column(Modifier.fillMaxSize()) {
        Box(
            Modifier.weight(1f).tabContent().then(
                if (underBanner) Modifier.consumeWindowInsets(gestures) else Modifier,
            ),
        ) { area(if (!bar && !underBanner) gestures else WindowInsets(0)) }
        OfflineBanner(
            banner.visibility,
            if (underBanner) Modifier.windowInsetsPadding(gestures) else Modifier,
            banner.message,
        )
        if (bar) AppBottomNavigationBar(tabs, onSelect)
    }
}

/** The offline strip of the tabs: whether it shows, and the words of the page, if it has its own. */
internal data class ShellBanner(
    val visibility: BannerVisibility,
    val message: Int?,
)
