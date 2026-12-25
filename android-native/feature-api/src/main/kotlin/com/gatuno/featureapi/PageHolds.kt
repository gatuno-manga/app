package com.gatuno.featureapi

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState

/** Where a page tells the host that it holds the ways out of it; a page uses [HoldPage]. */
fun interface PageHolds {
    /**
     * Holds the page until the answer is called. The host calls [onLeave] each time it stops something
     * that would leave the page.
     */
    fun hold(onLeave: () -> Unit): () -> Unit

    companion object {
        /** What a page gets where there is no host: only Back is held. */
        val None = PageHolds { {} }
    }
}

/**
 * Keeps the user on the page while [onLeave] is not `null` (#866), for a page that would lose
 * something the user cannot get back. Back, its gesture and the arrow of the host do not leave it,
 * and neither do another row of the settings list, a tap on the selected tab and a destination that
 * would cover or replace it: each calls [onLeave] instead, where the page says why, in a live region.
 *
 * Another tab may still be shown: the page stays as it is to return to. The end of the session, a
 * change of server and the lock are never held, and the hold ends when this leaves the composition.
 */
@Composable
fun HoldPage(
    holds: PageHolds,
    onLeave: (() -> Unit)?,
) {
    val holding = onLeave != null
    val say by rememberUpdatedState(onLeave)
    DisposableEffect(holds, holding) {
        val release = if (holding) holds.hold { say?.invoke() } else null
        onDispose { release?.invoke() }
    }
    BackHandler(enabled = holding) { say?.invoke() }
}
