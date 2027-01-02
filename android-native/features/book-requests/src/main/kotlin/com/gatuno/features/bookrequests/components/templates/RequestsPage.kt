package com.gatuno.features.bookrequests.components.templates

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.molecules.Notices
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.components.templates.aboveKeyboard
import com.gatuno.designsystem.R as DesignR

/**
 * The layout of the pages of the book requests: the top bar with its [actions] over the [content],
 * which stays above the keyboard and the gesture bar, and the [notices] over its end.
 */
@Composable
internal fun RequestsPage(
    bar: RequestsBar,
    notices: SnackbarHostState,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable BoxScope.() -> Unit,
) {
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            val back = BackAction(stringResource(DesignR.string.page_back), bar.onBack)
            AppTopBar(bar.title, back = back, actions = actions)
            Box(Modifier.weight(1f).fillMaxWidth().aboveKeyboard()) {
                content()
                Notices(notices, Modifier.align(Alignment.BottomCenter))
            }
        }
    }
}
