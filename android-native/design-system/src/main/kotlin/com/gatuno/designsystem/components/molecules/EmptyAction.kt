package com.gatuno.designsystem.components.molecules

import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState

/** The action under an empty view's message, such as a retry. */
data class EmptyAction(
    val label: ButtonLabel,
    val onClick: () -> Unit,
    val state: ButtonState = ButtonState.Enabled,
)
