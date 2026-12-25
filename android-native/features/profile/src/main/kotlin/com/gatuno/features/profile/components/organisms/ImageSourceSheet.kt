package com.gatuno.features.profile.components.organisms

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.ProfileImageKind
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.profile.ImageSource
import com.gatuno.features.profile.R
import com.gatuno.features.profile.components.molecules.SheetAction

private val SheetShape = RoundedCornerShape(topStart = GatunoRadius.xl, topEnd = GatunoRadius.xl)

/**
 * The image sheet (`USER-C7`): the gallery or the camera for a new image of [kind]. Material keeps it
 * at 640 dp in a wide window and above the gesture area.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ImageSourceSheet(
    kind: ProfileImageKind,
    onChoose: (ImageSource) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalGatunoColors.current
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        modifier = modifier,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        shape = SheetShape,
        // The token is translucent over a blur, which a window cannot have on every device.
        containerColor = colors.contextMenuBg.compositeOver(MaterialTheme.colorScheme.background),
        scrimColor = colors.overlay,
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = GatunoSpacing.sm)) {
            SheetTitle(kind)
            HorizontalDivider(color = colors.divider)
            Sources(onChoose)
        }
    }
}

@Composable
private fun ColumnScope.Sources(onChoose: (ImageSource) -> Unit) {
    SheetAction(
        icon = ActionIcons.Gallery,
        label = stringResource(R.string.profile_user_image_source_gallery),
        onClick = { onChoose(ImageSource.Gallery) },
    )
    SheetAction(
        icon = ActionIcons.Camera,
        label = stringResource(R.string.profile_user_image_source_camera),
        onClick = { onChoose(ImageSource.Camera) },
    )
}

@Composable
private fun SheetTitle(kind: ProfileImageKind) {
    Text(
        text = stringResource(kind.editLabelRes()),
        modifier =
            Modifier
                .fillMaxWidth()
                .padding(start = GatunoSpacing.x2l, end = GatunoSpacing.x2l, bottom = GatunoSpacing.lg)
                .semantics { heading() },
        style = MaterialTheme.typography.titleMedium,
        color = MaterialTheme.colorScheme.onBackground,
    )
}
