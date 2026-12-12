package com.gatuno.featureapi

import androidx.compose.runtime.Composable

/** A screen of a destination. It receives the "tab reselected" signal; most screens ignore it. */
typealias FeatureScreen = @Composable (TabReselected) -> Unit
