package com.gatuno.features.profile.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.ProfileIcons
import com.gatuno.designsystem.components.atoms.FallbackImage
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingLabel
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.R as DesignR

internal val AvatarSide = 96.dp
private val PersonIconSize = 48.dp
private val RingWidth = 2.dp
private val DiscSize = 32.dp
private val DiscIconSize = 16.dp

/** Whose avatar it is; it picks what shows without a photo. */
internal enum class AvatarOwner {
    /** The person icon on a tinted circle, with the ring. */
    User,

    /** The bare person icon. */
    Guest,
}

/**
 * The avatar of the page (`Core/Atom/Avatar/Perfil`, 96 dp). It is one button, named by the label of
 * [image] (`USER-A1`); the disc on it only shows that it can be changed.
 */
@Composable
internal fun ProfileAvatar(
    image: EditableImage,
    owner: AvatarOwner,
    onEdit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val uploading = image.mode == ImageMode.Uploading
    val busy = stringResource(DesignR.string.common_loading)
    val label = image.editLabel
    val presses = remember { MutableInteractionSource() }
    Box(
        modifier
            .size(AvatarSide)
            .semantics(mergeDescendants = true) {
                if (uploading) uploadingImage(label, busy) else contentDescription = label
            }.then(if (uploading) Modifier else Modifier.editButton(image.mode, presses, onEdit)),
    ) {
        Box(Modifier.clip(CircleShape).indication(presses, ripple())) {
            if (owner == AvatarOwner.Guest) GuestPicture() else UserPicture(image.url)
        }
        if (uploading) {
            UploadOverlay(CircleShape) { LoadingIndicator(LoadingSize.Medium, label = LoadingLabel.Decorative) }
        } else {
            EditDisc(image.mode)
        }
    }
}

/** The press shows on the picture alone: a clip here would cut the disc, which reaches past the circle. */
private fun Modifier.editButton(
    mode: ImageMode,
    presses: MutableInteractionSource,
    onEdit: () -> Unit,
): Modifier =
    clickable(
        interactionSource = presses,
        indication = null,
        enabled = mode == ImageMode.Editable,
        role = Role.Button,
        onClick = onEdit,
    )

@Composable
private fun GuestPicture() {
    Icon(ProfileIcons.Person, null, Modifier.size(AvatarSide), MaterialTheme.colorScheme.onBackground)
}

@Composable
private fun UserPicture(url: String?) {
    val primary = MaterialTheme.colorScheme.primary
    FallbackImage(
        resource = url?.takeIf(String::isNotEmpty)?.let(ImageResource::Url),
        modifier =
            Modifier
                .fillMaxSize()
                .clip(CircleShape)
                .background(LocalGatunoColors.current.primary15)
                .border(RingWidth, primary, CircleShape),
    ) {
        Icon(ProfileIcons.Person, null, Modifier.size(PersonIconSize), primary)
    }
}

@Composable
private fun BoxScope.EditDisc(mode: ImageMode) {
    Box(
        Modifier
            .align(Alignment.BottomEnd)
            .alpha(if (mode == ImageMode.Locked) DISABLED_ALPHA else 1f)
            .size(DiscSize)
            .background(MaterialTheme.colorScheme.surfaceContainerHighest, CircleShape)
            .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Icon(ActionIcons.Edit, null, Modifier.size(DiscIconSize), MaterialTheme.colorScheme.onBackground)
    }
}
