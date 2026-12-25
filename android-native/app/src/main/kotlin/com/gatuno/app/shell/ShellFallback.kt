package com.gatuno.app.shell

import androidx.navigation.NavOptionsBuilder
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Mounting
import com.gatuno.featureapi.route.DestinationCodec

/**
 * Replaces the only screen of the root with the pop fallback the app crate names (`READ-R4`). The
 * shell names no destination for it: the value is read at the moment of the request. Answers
 * false when the app crate refuses.
 */
internal fun ShellController.showFallback(): Boolean {
    val fallback =
        try {
            core.app().popFallback()
        } catch (_: ErrorCode) {
            return false
        }
    val root = stacks.root
    val gone: NavOptionsBuilder.() -> Unit = { popUpTo(root.graph.id) { inclusive = true } }
    if (table.mounting(fallback) == Mounting.OUTSIDE_TABS) {
        root.navigate(DestinationCodec.toRoute(fallback), gone)
    } else {
        root.navigate(TABS_ROUTE, gone)
        show(fallback)
    }
    return true
}
