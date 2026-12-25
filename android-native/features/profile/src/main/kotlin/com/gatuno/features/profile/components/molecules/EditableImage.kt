package com.gatuno.features.profile.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.stateDescription
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The alpha of a control that takes no tap. */
internal const val DISABLED_ALPHA = 0.38f

/** What can be done with an image of the profile. */
internal enum class ImageMode {
    /** Its edit control opens the image sheet. */
    Editable,

    /** Its edit control is disabled: a guest (`USER-C13`). */
    Locked,

    /** A new one is on its way: it is dimmed and has no edit control (`USER-C12`). */
    Uploading,
}

/** One image of the profile: its [url], what can be done with it, and the [editLabel] that names it. */
@Immutable
internal data class EditableImage(
    val url: String?,
    val mode: ImageMode,
    val editLabel: String,
)

/**
 * What a screen reader is told about an image that uploads (`USER-A1`, `USER-G5`): a live region
 * named after the image, busy as [state] says.
 */
internal fun SemanticsPropertyReceiver.uploadingImage(
    label: String,
    state: String,
) {
    contentDescription = label
    stateDescription = state
    liveRegion = LiveRegionMode.Polite
}

/** Dims the image under it and centres the [indicator]. */
@Composable
internal fun UploadOverlay(
    shape: Shape,
    modifier: Modifier = Modifier,
    indicator: @Composable BoxScope.() -> Unit,
) {
    Box(
        modifier.fillMaxSize().background(LocalGatunoColors.current.overlay, shape),
        contentAlignment = Alignment.Center,
        content = indicator,
    )
}
