package com.gatuno.features.authentication.components.organisms

import androidx.compose.runtime.Immutable
import com.gatuno.features.authentication.components.molecules.FieldInput

/** What is typed in the fields of the sign-up. */
@Immutable
internal class SignUpTyped(
    val email: FieldInput,
    val password: FieldInput,
    val confirmation: FieldInput,
)
