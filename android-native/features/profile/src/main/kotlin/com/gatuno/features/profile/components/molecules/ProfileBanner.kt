package com.gatuno.features.profile.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.FallbackImage
import com.gatuno.designsystem.components.atoms.LoadingIndicator
import com.gatuno.designsystem.components.atoms.LoadingLabel
import com.gatuno.designsystem.components.atoms.LoadingSize
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.R as DesignR

internal val BannerHeight = 140.dp
internal val BannerShape = RoundedCornerShape(GatunoRadius.lg)

/** The part of the banner the avatar leaves free, where the indicator is centred. */
private val AboveAvatar = 88.dp
private val BackingSize = 40.dp
private val TargetSize = 48.dp

/**
 * The banner of the page: the picture, or the plain block when there is none, and its edit button.
 * The picture is decoration and not in semantics (`USER-A2`); the button carries the label.
 */
@Composable
internal fun ProfileBanner(
    image: EditableImage,
    onEdit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(modifier.fillMaxWidth().height(BannerHeight)) {
        FallbackImage(
            resource = image.url?.takeIf(String::isNotEmpty)?.let(ImageResource::Url),
            modifier =
                Modifier
                    .fillMaxSize()
                    .clip(BannerShape)
                    .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        )
        if (image.mode == ImageMode.Uploading) {
            UploadingBanner(image.editLabel)
        } else {
            EditButton(image, onEdit, Modifier.align(Alignment.TopEnd).padding(GatunoSpacing.sm - Overhang))
        }
    }
}

/** How far the 48 dp target reaches past the 40 dp backing, which is what sits 8 dp from the edges. */
private val Overhang = (TargetSize - BackingSize) / 2

@Composable
private fun UploadingBanner(label: String) {
    val busy = stringResource(DesignR.string.common_loading)
    UploadOverlay(BannerShape, Modifier.semantics(mergeDescendants = true) { uploadingImage(label, busy) }) {
        Box(Modifier.align(Alignment.TopCenter).height(AboveAvatar), contentAlignment = Alignment.Center) {
            LoadingIndicator(LoadingSize.Large, label = LoadingLabel.Decorative)
        }
    }
}

/** The icon button over a backing of its own, so that it can be read on any picture. */
@Composable
private fun EditButton(
    image: EditableImage,
    onEdit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val editable = image.mode == ImageMode.Editable
    Box(modifier.size(TargetSize), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .alpha(if (editable) 1f else DISABLED_ALPHA)
                .size(BackingSize)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest, shape)
                .border(1.dp, MaterialTheme.colorScheme.outline, shape),
        )
        AppIconButton(ActionIcons.Edit, image.editLabel, onEdit.takeIf { editable })
    }
}
