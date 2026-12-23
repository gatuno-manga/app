package com.gatuno.designsystem.components.atoms

/**
 * The test tags of what the image atom draws in place of a picture. None of it is said by a
 * screen reader: the tile has only its tag, the others are left out of semantics apart from
 * theirs, and the atom says what they stand for.
 */
internal object ImageTestTags {
    const val BLURHASH = "image-blurhash"
    const val PLAIN = "image-plain"
    const val ERROR = "image-error"
    const val ERROR_LABEL = "image-error-label"
}
