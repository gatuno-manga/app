package com.gatuno.features.authentication.components.organisms

import androidx.compose.runtime.Immutable

/** A label and what a tap on it does. */
@Immutable
internal class FormAction(
    val label: String,
    val onClick: () -> Unit,
)
