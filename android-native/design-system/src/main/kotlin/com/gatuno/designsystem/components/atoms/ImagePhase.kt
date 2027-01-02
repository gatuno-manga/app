package com.gatuno.designsystem.components.atoms

import coil3.compose.AsyncImagePainter

/** Where the request of an image is. */
internal enum class ImagePhase {
    Loading,
    Loaded,
    Failed,
}

/** The phase after [state]. A failed image that is asked for again stays failed until it loads. */
internal fun ImagePhase.next(state: AsyncImagePainter.State): ImagePhase =
    when (state) {
        is AsyncImagePainter.State.Success -> ImagePhase.Loaded
        is AsyncImagePainter.State.Error -> ImagePhase.Failed

        is AsyncImagePainter.State.Empty, is AsyncImagePainter.State.Loading -> {
            if (this == ImagePhase.Failed) this else ImagePhase.Loading
        }
    }
