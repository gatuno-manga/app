package com.gatuno.features.profile.components.templates

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.PanePlacement
import com.gatuno.features.profile.R

/** The content is 432 dp at most: the 480 dp of a form without its side padding. */
private val ColumnMaxWidth = 432.dp
private val CardShape = RoundedCornerShape(GatunoRadius.xl)

/**
 * The layout of the profile page (#414): one centred column that scrolls. Below 600 dp it is the
 * page; from there it is in the bordered detail card. As a page it has its own top bar; in the
 * detail pane the shell draws the bar, and the title is the heading of the card.
 */
@Composable
internal fun ProfileFrame(
    placement: PanePlacement,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val title = stringResource(R.string.profile_user_me_title)
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            if (placement == PanePlacement.DetailPane) {
                DetailCard(Modifier.padding(start = GatunoSpacing.lg)) { ProfileColumn(title, content) }
            } else {
                AppTopBar(title, back = BackAction(stringResource(R.string.profile_user_me_back), onBack))
                if (isCompact()) {
                    ProfileColumn(heading = null, content = content)
                } else {
                    val margins = Modifier.padding(start = GatunoSpacing.x2l, top = GatunoSpacing.x2l)
                    DetailCard(margins) { ProfileColumn(heading = null, content = content) }
                }
            }
        }
    }
}

@Composable
private fun isCompact(): Boolean {
    val width = LocalWindowInfo.current.containerSize.width
    return with(LocalDensity.current) { width.toDp() } < GatunoSizes.breakpointMedium
}

/** The detail card of the shell pages (#388). It ends above the gesture area. */
@Composable
private fun DetailCard(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val bottom =
        WindowInsets.safeDrawing
            .only(WindowInsetsSides.Bottom)
            .union(WindowInsets(bottom = GatunoSpacing.lg))
    Box(
        modifier
            .padding(end = GatunoSpacing.x2l)
            .windowInsetsPadding(bottom)
            .fillMaxSize()
            .clip(CardShape)
            .border(1.dp, MaterialTheme.colorScheme.outline, CardShape),
    ) {
        content()
    }
}

@Composable
private fun ProfileColumn(
    heading: String?,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(GatunoSpacing.x2l),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
    ) {
        if (heading != null) {
            Text(
                text = heading,
                modifier = Modifier.fillMaxWidth().semantics { heading() },
                style = MaterialTheme.typography.titleLarge,
                color = MaterialTheme.colorScheme.onBackground,
            )
        }
        Column(
            Modifier.widthIn(max = ColumnMaxWidth).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
            content = content,
        )
    }
}
