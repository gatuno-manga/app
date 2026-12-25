package com.gatuno.featureapi

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.Destination

/**
 * Where the shell draws a screen: on its own, or in a pane of the list-detail layout it shows from
 * 840 dp (`SET-C16`, #594). The layout is a rendering mode of the shell: the destinations and the
 * stack are the same at every width, and a feature never hosts another feature's page.
 *
 * A screen reads it from [ScreenContext.pane] and changes only its chrome, never its state.
 */
@Immutable
sealed interface PanePlacement {
    /** A screen of its own: it draws its own top bar and, for a sub-page, a back arrow. */
    data object Page : PanePlacement

    /**
     * The list of the layout (the settings hub). The shell draws the one top bar above both panes,
     * so the screen draws none. It marks the row of [selected] as selected, and exposes that
     * state to accessibility services, so the open sub-page is the one highlighted. [selected] is
     * `null` while there is nothing to highlight.
     */
    data class ListPane(
        val selected: Destination?,
    ) : PanePlacement

    /**
     * The detail of the layout. The shell draws the top bar above both panes, so the screen draws
     * none and shows its title as the heading of the pane.
     */
    data object DetailPane : PanePlacement
}
