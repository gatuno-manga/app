package com.gatuno.features.profile

import androidx.core.content.FileProvider

/**
 * The provider of the file a camera app writes a photo to (#574). Its own class, so its manifest
 * entry and its paths do not merge with the `FileProvider` of another module. It is not exported:
 * the capture intent grants its one URI.
 */
class ProfileImageProvider : FileProvider(R.xml.profile_image_paths) {
    internal companion object {
        const val AUTHORITY_SUFFIX = ".profile-images"
    }
}
