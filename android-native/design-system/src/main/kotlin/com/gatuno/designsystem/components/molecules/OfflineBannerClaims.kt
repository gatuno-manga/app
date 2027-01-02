package com.gatuno.designsystem.components.molecules

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.compose.LifecycleStartEffect

/**
 * The pages on screen that say nothing is saved. While there is one, the shell shows no
 * [OfflineBanner], which would say saved data is on screen.
 */
class OfflineBannerClaims {
    private var claims by mutableIntStateOf(0)

    val silenced: Boolean get() = claims > 0

    internal fun add() {
        claims++
    }

    internal fun remove() {
        claims--
    }
}

/** Null where no banner can show, such as a screen outside the tabs. */
val LocalOfflineBannerClaims = staticCompositionLocalOf<OfflineBannerClaims?> { null }

/** Claims while the page that calls it is started: the page of a hidden tab is only created. */
@Composable
internal fun SilenceOfflineBanner() {
    val claims = LocalOfflineBannerClaims.current ?: return
    LifecycleStartEffect(claims) {
        claims.add()
        onStopOrDispose { claims.remove() }
    }
}
