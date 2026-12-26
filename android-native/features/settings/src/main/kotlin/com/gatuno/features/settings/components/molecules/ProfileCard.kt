package com.gatuno.features.settings.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.SettingsCard
import com.gatuno.designsystem.components.ListIcons
import com.gatuno.designsystem.components.atoms.AvatarSize
import com.gatuno.designsystem.components.atoms.GuestAvatar
import com.gatuno.designsystem.components.atoms.UserAvatar
import com.gatuno.designsystem.components.molecules.RowSelection
import com.gatuno.designsystem.components.molecules.listRow
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.R
import com.gatuno.designsystem.R as DesignR

private val Gap = 14.dp
private val ArrowSize = 20.dp

/**
 * `App/Molecule/Perfil/Cartão` (`SET-C9`): the picture, the name and the email of the user, or an
 * invitation to sign in for a guest. A user nothing is known of yet has a neutral name. The whole card
 * is one button, read as its name and its second line; the picture is decoration.
 */
@Composable
internal fun ProfileCard(
    card: SettingsCard,
    selection: RowSelection,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth().listRow(selection, onClick).padding(vertical = GatunoSpacing.md),
        horizontalArrangement = Arrangement.spacedBy(Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        when (card) {
            SettingsCard.Guest -> GuestAvatar(AvatarSize.Large)
            SettingsCard.Unnamed -> UserAvatar(null, AvatarSize.Large)
            is SettingsCard.Known -> UserAvatar(card.avatarUrl, AvatarSize.Large)
        }
        Lines(nameOf(card), secondLineOf(card), Modifier.weight(1f))
        Icon(ListIcons.Open, contentDescription = null, Modifier.size(ArrowSize))
    }
}

@Composable
private fun nameOf(card: SettingsCard): String =
    when (card) {
        SettingsCard.Guest -> stringResource(DesignR.string.common_guest)
        SettingsCard.Unnamed -> stringResource(DesignR.string.common_profile)
        is SettingsCard.Known -> card.displayName
    }

/** Null when there is nothing to say: the email is empty when the server sent none. */
@Composable
private fun secondLineOf(card: SettingsCard): String? =
    when (card) {
        SettingsCard.Guest -> stringResource(R.string.settings_hub_guest_sign_in)
        SettingsCard.Unnamed -> null
        is SettingsCard.Known -> card.email.ifEmpty { null }
    }

@Composable
private fun Lines(
    name: String,
    second: String?,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(name, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleLarge)
        if (second != null) {
            Text(
                text = second,
                color = LocalGatunoColors.current.textSecondary,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}
