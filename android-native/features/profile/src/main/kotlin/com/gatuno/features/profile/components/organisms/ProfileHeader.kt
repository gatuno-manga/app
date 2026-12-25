package com.gatuno.features.profile.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ProfileEditing
import com.gatuno.core.ffi.ProfileIdentity
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.core.ffi.ProfileState
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.profile.ProfileWork
import com.gatuno.features.profile.R
import com.gatuno.features.profile.components.molecules.AvatarOwner
import com.gatuno.features.profile.components.molecules.AvatarSide
import com.gatuno.features.profile.components.molecules.BannerHeight
import com.gatuno.features.profile.components.molecules.BannerShape
import com.gatuno.features.profile.components.molecules.EditableImage
import com.gatuno.features.profile.components.molecules.ImageMode
import com.gatuno.features.profile.components.molecules.ProfileAvatar
import com.gatuno.features.profile.components.molecules.ProfileBanner
import com.gatuno.features.profile.isUploading
import com.gatuno.designsystem.R as DesignR

/** The circle of the page colour that separates the avatar from the banner. */
private val HaloSize = 104.dp

/** The banner and the half of the avatar below it. */
private val HeaderHeight = BannerHeight + HaloSize / 2
private val NameSkeletonWidth = 150.dp
private val EmailSkeletonWidth = 200.dp

/** The label of the edit control of an image, which also titles its sheet. */
@StringRes
internal fun ProfileImageKind.editLabelRes(): Int =
    when (this) {
        ProfileImageKind.AVATAR -> R.string.profile_user_image_edit_avatar
        ProfileImageKind.BANNER -> R.string.profile_user_image_edit_banner
    }

/** Who the page shows (`USER-C1`): the banner, the avatar over its edge, the name and the email. */
@Composable
internal fun ProfileHeader(
    state: ProfileState,
    work: ProfileWork,
    onEdit: (ProfileImageKind) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (state.identity == ProfileIdentity.Loading) {
        HeaderSkeleton(modifier)
        return
    }
    val owner = if (state.identity == ProfileIdentity.Guest) AvatarOwner.Guest else AvatarOwner.User
    val avatar = editableImage(state, work, ProfileImageKind.AVATAR)
    val banner = editableImage(state, work, ProfileImageKind.BANNER)
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
        HeaderLayout(
            banner = { ProfileBanner(banner, onEdit = { onEdit(ProfileImageKind.BANNER) }) },
            avatar = { ProfileAvatar(avatar, owner, onEdit = { onEdit(ProfileImageKind.AVATAR) }) },
        )
        IdentityText(state.identity)
    }
}

@Composable
private fun editableImage(
    state: ProfileState,
    work: ProfileWork,
    kind: ProfileImageKind,
): EditableImage {
    val known = state.identity as? ProfileIdentity.Known
    return EditableImage(
        url = if (kind == ProfileImageKind.AVATAR) known?.avatarUrl else known?.bannerUrl,
        mode =
            when {
                isUploading(state, work, kind) -> ImageMode.Uploading
                state.editing == ProfileEditing.AVAILABLE -> ImageMode.Editable
                else -> ImageMode.Locked
            },
        editLabel = stringResource(kind.editLabelRes()),
    )
}

/** The avatar centred on the lower edge of the banner. */
@Composable
private fun HeaderLayout(
    banner: @Composable () -> Unit,
    avatar: @Composable () -> Unit,
) {
    Box(Modifier.fillMaxWidth().height(HeaderHeight)) {
        banner()
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .size(HaloSize)
                .background(MaterialTheme.colorScheme.background, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            avatar()
        }
    }
}

/** The name of [identity]. A user nothing is known of has the neutral one of the profile action. */
@Composable
private fun nameOf(identity: ProfileIdentity): String =
    when (identity) {
        ProfileIdentity.Guest -> stringResource(DesignR.string.common_guest)
        is ProfileIdentity.Known -> identity.displayName
        ProfileIdentity.Loading, ProfileIdentity.Unnamed -> stringResource(DesignR.string.common_profile)
    }

/** The name and the email. */
@Composable
private fun IdentityText(identity: ProfileIdentity) {
    val email = (identity as? ProfileIdentity.Known)?.email
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Text(
            text = nameOf(identity),
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onBackground,
            textAlign = TextAlign.Center,
        )
        if (!email.isNullOrEmpty()) {
            Text(
                text = email,
                style = MaterialTheme.typography.bodyMedium,
                color = LocalGatunoColors.current.textSecondary,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/** The same shapes while nothing is known; a screen reader is told once that the page loads. */
@Composable
private fun HeaderSkeleton(modifier: Modifier = Modifier) {
    val loading = stringResource(DesignR.string.common_loading)
    val color = LocalGatunoColors.current.text10
    Column(
        modifier.fillMaxWidth().semantics(mergeDescendants = true) {
            contentDescription = loading
            liveRegion = LiveRegionMode.Polite
        },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        HeaderLayout(
            banner = { Box(Modifier.fillMaxWidth().height(BannerHeight).background(color, BannerShape)) },
            avatar = { Box(Modifier.size(AvatarSide).background(color, CircleShape)) },
        )
        SkeletonTextLine(width = NameSkeletonWidth)
        SkeletonTextLine(width = EmailSkeletonWidth)
    }
}
