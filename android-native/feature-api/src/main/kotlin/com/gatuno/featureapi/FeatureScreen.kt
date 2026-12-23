package com.gatuno.featureapi

import androidx.compose.runtime.Composable

/**
 * A screen of a destination. It receives the [ScreenContext] the host builds: the `Core` to
 * build its ViewModel with (`screenViewModel(context.core, ::MyViewModel)`) and the "tab
 * reselected" signal, which most screens ignore.
 */
typealias FeatureScreen = @Composable (ScreenContext) -> Unit
