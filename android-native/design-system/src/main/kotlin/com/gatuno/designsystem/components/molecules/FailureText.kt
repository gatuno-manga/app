package com.gatuno.designsystem.components.molecules

import androidx.compose.runtime.Immutable

/** What an [ErrorView] says: the [message] and, where it is known, why it happened under it. */
@Immutable
data class FailureText(
    val message: String,
    val detail: String? = null,
)
