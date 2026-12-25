package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.UserIcon
import com.gatuno.designsystem.theme.LocalGatunoColors

private val TargetSize = 48.dp
private val AvatarSide = 24.dp
private val FallbackIconSize = 12.dp

/**
 * The profile slot at the end of the top bar (`Core/Atom/Avatar/Perfil`, 24 dp): the photo of the
 * user, the user icon on a tinted circle when there is none, the bare icon for a guest, or a
 * neutral circle while [profile] is null. The button carries the name, so the picture has none.
 * It draws what it is given: the tab root that holds it watches the summary and opens the settings.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProfileAction(
    profile: ProfileSummary?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val label = labelOf(profile)
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(label) } },
        state = rememberTooltipState(),
        modifier = modifier,
    ) {
        IconButton(onClick = onClick, modifier = Modifier.size(TargetSize).semantics { contentDescription = label }) {
            ProfilePicture(profile)
        }
    }
}

@Composable
private fun labelOf(profile: ProfileSummary?): String =
    when (profile) {
        ProfileSummary.Guest -> stringResource(R.string.common_sign_in)
        is ProfileSummary.SignedIn ->
            profile.displayName?.let { stringResource(R.string.common_profile_named, it) }
                ?: stringResource(R.string.common_profile)
        null -> stringResource(R.string.common_profile)
    }

@Composable
private fun ProfilePicture(profile: ProfileSummary?) {
    when (profile) {
        ProfileSummary.Guest ->
            Icon(UserIcon, null, Modifier.size(AvatarSide), MaterialTheme.colorScheme.onBackground)
        is ProfileSummary.SignedIn -> Avatar(profile.avatarUrl)
        null -> AvatarCircle(LocalGatunoColors.current.text10)
    }
}

@Composable
private fun Avatar(url: String?) {
    if (url.isNullOrEmpty()) {
        AvatarCircle(LocalGatunoColors.current.primary15) {
            Icon(UserIcon, null, Modifier.size(FallbackIconSize), MaterialTheme.colorScheme.primary)
        }
    } else {
        AppImage(ImageResource.Url(url), ImageStyle.avatar(AvatarSize.Small), contentDescription = null)
    }
}

@Composable
private fun AvatarCircle(
    color: Color,
    content: @Composable () -> Unit = {},
) {
    Box(Modifier.size(AvatarSide).background(color, CircleShape), contentAlignment = Alignment.Center) { content() }
}
