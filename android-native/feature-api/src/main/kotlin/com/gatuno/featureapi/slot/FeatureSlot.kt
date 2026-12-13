package com.gatuno.featureapi.slot

/**
 * The closed list of places the host draws a composable that is not a destination. An
 * entry may fill one with `FeatureEntry.slot`; [FeatureRegistry][com.gatuno.featureapi.FeatureRegistry]
 * fails when two entries fill the same one.
 */
enum class FeatureSlot {
    /** The lock cover the host draws above the stack; it comes from `app-lock`. */
    LockCover,
}
