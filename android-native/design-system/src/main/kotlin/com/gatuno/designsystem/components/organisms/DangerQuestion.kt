package com.gatuno.designsystem.components.organisms

import androidx.compose.runtime.Immutable

/** What a dialog asks before something is lost: the question, what ends and what is kept, and the action. */
@Immutable
data class DangerQuestion(
    val title: String,
    val text: String,
    val confirm: String,
)
