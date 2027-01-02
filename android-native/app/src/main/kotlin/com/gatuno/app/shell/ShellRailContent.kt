package com.gatuno.app.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.OfflineBanner

/** What stands beside the rail: the banner, when it shows, over the tab area. */
@Composable
internal fun RailContent(
    banner: ShellBanner,
    modifier: Modifier = Modifier,
    area: @Composable (foot: WindowInsets) -> Unit,
) {
    val shown = banner.visibility == BannerVisibility.Visible
    Column(modifier.tabContent()) {
        // The banner is the first item of the column: it clears the status bar and a
        // cutout itself, and the screens below no longer see that inset.
        val top = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.End)
        OfflineBanner(
            banner.visibility,
            if (shown) Modifier.windowInsetsPadding(top) else Modifier,
            banner.message,
        )
        Box(Modifier.weight(1f).then(if (shown) Modifier.consumeWindowInsets(top) else Modifier)) {
            area(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
        }
    }
}
