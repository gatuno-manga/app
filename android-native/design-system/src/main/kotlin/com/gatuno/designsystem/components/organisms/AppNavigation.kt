package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.molecules.AppNavItem
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.NavItemExtent

/** What keeps a label that widens the rail off the edge of the screen. */
private val RailLabelInset = 4.dp

/**
 * The bottom bar for windows below 600 dp (`HOME-C13`): [NavItemExtent] high, plus the gesture
 * inset below it. The tabs share the width equally.
 * A screen reader reads the bar as one group, as it does the rail.
 */
@Composable
fun AppBottomNavigationBar(
    state: AppNavState,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .semantics { isTraversalGroup = true }
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.background)
                .windowInsetsPadding(WindowInsets.navigationBars),
    ) {
        Row(modifier = Modifier.fillMaxWidth().height(NavItemExtent)) {
            state.tabs.forEachIndexed { index, tab ->
                AppNavItem(
                    tab = tab,
                    selected = index == state.selectedIndex,
                    onClick = { onSelect(index) },
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                )
            }
        }
    }
}

/**
 * The rail for windows from 600 dp up (`HOME-C13`): 80 dp wide, items 80 dp high (`HOME-A5`). The
 * [windowInsets] are added to that width, so a cutout never takes room from the labels, and the
 * rail grows when a large font scale makes a label wider than that.
 */
@Composable
fun AppNavigationRail(
    state: AppNavState,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    windowInsets: WindowInsets = railInsets(),
) {
    Column(
        modifier =
            modifier
                .semantics { isTraversalGroup = true }
                .fillMaxHeight()
                .background(MaterialTheme.colorScheme.background)
                .windowInsetsPadding(windowInsets)
                .width(IntrinsicSize.Max)
                .widthIn(min = NavItemExtent),
        verticalArrangement = Arrangement.Top,
    ) {
        state.tabs.forEachIndexed { index, tab ->
            AppNavItem(
                tab = tab,
                selected = index == state.selectedIndex,
                onClick = { onSelect(index) },
                modifier = Modifier.fillMaxWidth().height(NavItemExtent),
                labelInset = RailLabelInset,
            )
        }
    }
}

@Composable
private fun railInsets(): WindowInsets =
    WindowInsets.systemBars
        .union(WindowInsets.displayCutout)
        .only(WindowInsetsSides.Start + WindowInsetsSides.Vertical)
