package com.gatuno.designsystem.components.molecules

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.compose.LifecycleStartEffect

/**
 * The pages on screen that say nothing is saved. While there is one, the shell shows no
 * [OfflineBanner], which would say saved data is on screen. A page can also give the strip its own
 * words ([OfflineBannerMessage]).
 */
class OfflineBannerClaims {
    private var claims by mutableIntStateOf(0)

    private val worded = mutableStateListOf<Int>()

    val silenced: Boolean get() = claims > 0

    /** The words of the page started last that has its own, or null for the shared ones. */
    @get:StringRes
    val message: Int? get() = worded.lastOrNull()

    internal fun add() {
        claims++
    }

    internal fun remove() {
        claims--
    }

    internal fun say(
        @StringRes message: Int,
    ) {
        worded.add(message)
    }

    internal fun unsay(
        @StringRes message: Int,
    ) {
        worded.remove(message)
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

/** While the page that calls it is started, the [OfflineBanner] of the shell says [message]. */
@Composable
fun OfflineBannerMessage(
    @StringRes message: Int,
) {
    val claims = LocalOfflineBannerClaims.current ?: return
    LifecycleStartEffect(claims, message) {
        claims.say(message)
        onStopOrDispose { claims.unsay(message) }
    }
}
