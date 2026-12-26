package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.UserIcon
import com.gatuno.designsystem.theme.LocalGatunoColors

private val RingWidth = 2.dp

/** The side of the person in an avatar without a photo. */
private val AvatarSize.person: Dp
    get() =
        when (this) {
            AvatarSize.Small -> 14.dp
            AvatarSize.Medium -> 28.dp
            AvatarSize.Large -> 32.dp
            AvatarSize.ExtraLarge -> 48.dp
        }

/**
 * `Core/Atom/Avatar/Perfil` with its ring: the photo at [url], or the person icon on a tinted circle
 * when there is none or it cannot be loaded. It is left out of semantics: what holds it has the name.
 */
@Composable
fun UserAvatar(
    url: String?,
    size: AvatarSize,
    modifier: Modifier = Modifier,
) {
    val primary = MaterialTheme.colorScheme.primary
    FallbackImage(
        resource = url?.takeIf(String::isNotEmpty)?.let(ImageResource::Url),
        modifier =
            modifier
                .size(size.side)
                .clip(CircleShape)
                .background(LocalGatunoColors.current.primary15)
                .border(RingWidth, primary, CircleShape),
    ) {
        Icon(UserIcon, null, Modifier.size(size.person), primary)
    }
}

/** The avatar of a guest: the person icon in a plain ring, left out of semantics as [UserAvatar] is. */
@Composable
fun GuestAvatar(
    size: AvatarSize,
    modifier: Modifier = Modifier,
) {
    val color = MaterialTheme.colorScheme.onBackground
    Box(modifier.size(size.side).border(RingWidth, color, CircleShape), contentAlignment = Alignment.Center) {
        Icon(UserIcon, null, Modifier.size(size.person), color)
    }
}
