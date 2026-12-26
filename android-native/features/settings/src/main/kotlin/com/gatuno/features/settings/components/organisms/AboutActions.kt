package com.gatuno.features.settings.components.organisms

import androidx.compose.runtime.Immutable
import com.gatuno.features.settings.LogAction

/** What the rows of the about page do. */
@Immutable
internal class AboutActions(
    val onLicences: () -> Unit,
    val onSource: () -> Unit,
    val onLogs: (LogAction) -> Unit,
)
