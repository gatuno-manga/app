package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.dropUnlessResumed
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.SensitiveContent
import com.gatuno.core.ffi.SettingsEntry
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.molecules.AppListItem
import com.gatuno.designsystem.components.molecules.AppSwitchRow
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.RowSelection
import com.gatuno.designsystem.components.molecules.SettingTile
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.PanePlacement
import com.gatuno.features.settings.HubGroup
import com.gatuno.features.settings.R
import com.gatuno.features.settings.components.atoms.SectionCaption
import com.gatuno.features.settings.components.molecules.ProfileCard
import com.gatuno.features.settings.components.molecules.iconOf
import com.gatuno.features.settings.components.molecules.textOf
import com.gatuno.features.settings.destinationOf
import com.gatuno.features.settings.group

/** The profile card and the entries of [state], in its order, each group under its caption. */
@Composable
internal fun SettingsList(
    state: SettingsHubState,
    pane: PanePlacement,
    actions: HubActions,
    modifier: Modifier = Modifier,
) {
    val entries = state.entries.filter { actions.opens(it) != null }
    Column(
        modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .aboveGestures()
            .padding(horizontal = GatunoSpacing.lg)
            .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.xl),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        val card = destinationOf(state.card)
        ProfileCard(state.card, selectionOf(card, pane), openOnce(actions, card))
        entries.forEachIndexed { index, entry ->
            if (entry.group != entries.getOrNull(index - 1)?.group) SectionCaption(stringResource(entry.group.caption))
            HubRow(state, entry, pane, actions)
            val last = entry.group != entries.getOrNull(index + 1)?.group
            if (last && entry.group == HubGroup.General) SensitiveRow(state.sensitiveContent, actions.showSensitive)
        }
    }
}

/** The switch of the sensitive content (`SET-C3`), the one row of the list that opens nothing. */
@Composable
private fun SensitiveRow(
    current: SensitiveContent,
    onChange: (SensitiveContent) -> Unit,
) {
    AppSwitchRow(
        text =
            ListItemText(
                stringResource(R.string.settings_hub_sensitive),
                stringResource(R.string.settings_hub_sensitive_desc),
            ),
        checked = current == SensitiveContent.SHOWN,
        onChange = { shown -> onChange(if (shown) SensitiveContent.SHOWN else SensitiveContent.HIDDEN) },
    ) {
        SettingTile(ListIcons.Hidden)
    }
}

@Composable
private fun HubRow(
    state: SettingsHubState,
    entry: SettingsEntry,
    pane: PanePlacement,
    actions: HubActions,
) {
    val destination = actions.opens(entry) ?: return
    AppListItem(
        icon = iconOf(entry),
        text = textOf(entry, state),
        onClick = openOnce(actions, destination),
        selection = selectionOf(destination, pane),
    )
}

/** Opens [destination]. A second tap while the page is already coming is dropped. */
@Composable
private fun openOnce(
    actions: HubActions,
    destination: Destination,
): () -> Unit = dropUnlessResumed { actions.open(destination) }

/** The rows select what the pane beside them shows; one whose destination covers the panes is a plain button. */
private fun selectionOf(
    destination: Destination,
    pane: PanePlacement,
): RowSelection =
    when {
        pane !is PanePlacement.ListPane -> RowSelection.None
        destination is Destination.SignIn || destination == Destination.RequestsList -> RowSelection.None
        destination == pane.selected -> RowSelection.Selected
        else -> RowSelection.NotSelected
    }

/** From medium up no bar of the shell is under the list, so what is at its end clears the gesture bar itself. */
@Composable
internal fun Modifier.aboveGestures(): Modifier {
    val wide = LocalWindowInfo.current.containerDpSize.width >= GatunoSizes.breakpointMedium
    return if (wide) windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)) else this
}
