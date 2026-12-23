package com.gatuno.designsystem.components.atoms

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.ImageIcon
import com.gatuno.designsystem.image.decodeBlurhash
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val ErrorIconSize = 24.dp
private val OutlineWidth = 1.dp
private const val ERROR_LABEL_LINES = 2

/** Tags a placeholder for the tests and leaves it out of semantics. */
private fun Modifier.placeholder(tag: String): Modifier = testTag(tag).clearAndSetSemantics {}

/** The picture [blurhash] stands for, or null when it is not a blurhash. */
private fun blurhashBitmap(blurhash: String): ImageBitmap? =
    decodeBlurhash(blurhash)?.let { pixels ->
        Bitmap.createBitmap(pixels.argb, pixels.width, pixels.height, Bitmap.Config.ARGB_8888).asImageBitmap()
    }

/**
 * What shows while an image loads: the picture of [blurhash] stretched over the slot, or the
 * plain skeleton colour when there is no blurhash or it cannot be decoded; the medium loading
 * indicator sits on top of either.
 */
@Composable
internal fun ImageLoadingPlaceholder(
    blurhash: String?,
    modifier: Modifier = Modifier,
) {
    val blurred = remember(blurhash) { blurhash?.let(::blurhashBitmap) }
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        if (blurred != null) {
            Image(
                bitmap = blurred,
                contentDescription = null,
                modifier = Modifier.fillMaxSize().placeholder(ImageTestTags.BLURHASH),
                contentScale = ContentScale.FillBounds,
                filterQuality = FilterQuality.Low,
            )
        } else {
            Box(Modifier.fillMaxSize().placeholder(ImageTestTags.PLAIN).background(LocalGatunoColors.current.text10))
        }
        LoadingIndicator(LoadingSize.Medium, label = LoadingLabel.Decorative)
    }
}

/** What shows when an image could not be loaded: an outlined tile with a glyph and its label. */
@Composable
internal fun ImageErrorPlaceholder(
    shape: Shape,
    modifier: Modifier = Modifier,
) {
    val ink = LocalGatunoColors.current.textSecondary
    Column(
        modifier =
            modifier
                .placeholder(ImageTestTags.ERROR)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                .border(OutlineWidth, MaterialTheme.colorScheme.outline, shape)
                .padding(GatunoSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(ImageIcon, contentDescription = null, modifier = Modifier.size(ErrorIconSize), tint = ink)
        Text(
            text = stringResource(R.string.common_image_unavailable),
            style = MaterialTheme.typography.labelMedium,
            color = ink,
            textAlign = TextAlign.Center,
            overflow = TextOverflow.Ellipsis,
            maxLines = ERROR_LABEL_LINES,
        )
    }
}
