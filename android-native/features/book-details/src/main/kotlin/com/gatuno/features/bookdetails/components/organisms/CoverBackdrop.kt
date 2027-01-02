package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.atoms.BackdropImage
import com.gatuno.designsystem.theme.LocalGatunoColors

private val BackdropHeight = 600.dp

private const val HAZE_AT = 0.3f
private const val DENSE_AT = 0.55f
private const val PAGE_AT = 0.85f

/**
 * `App/Atom/Livro/Fundo da capa`: the blurred cover behind the header, which fades into the page. It
 * moves up with the page by [offset], read only while drawing; null when the header is out of sight.
 * [onShow] is told whether there is a picture.
 */
@Composable
internal fun CoverBackdrop(
    cover: ImageResource,
    offset: () -> Int?,
    onShow: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier.fillMaxWidth().height(BackdropHeight).graphicsLayer {
            val away = offset()
            alpha = if (away == null) 0f else 1f
            translationY = -(away ?: 0).toFloat()
            // Drawn once and then only moved: a blur that is drawn again for each frame of a scroll is
            // slow, and it crashes the renderer of the emulator.
            compositingStrategy = CompositingStrategy.Offscreen
        },
    ) {
        BackdropImage(cover, Modifier.matchParentSize(), onShow)
        Box(Modifier.matchParentSize().background(fade()))
    }
}

/** The stops of the gradient of the frame. */
@Composable
private fun fade(): Brush {
    val page = MaterialTheme.colorScheme.background
    val colors = LocalGatunoColors.current
    return Brush.verticalGradient(
        0f to colors.appBackground2,
        HAZE_AT to colors.appBackground40,
        DENSE_AT to colors.appBackground75,
        PAGE_AT to page,
        1f to page,
    )
}
