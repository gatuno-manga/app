package com.gatuno.features.profile

import android.content.Context
import androidx.compose.runtime.Immutable

/** What the page uses of the device; a test gives its own. */
@Immutable
internal class ProfileDevice(
    val launchers: ImageLaunchers = SystemImageLaunchers,
    val images: (Context, String?) -> ProfileImages = { context, kept -> ProfileImages(context, kept) },
)
