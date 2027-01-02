package com.gatuno.features.bookrequests.components.templates

import androidx.compose.runtime.Immutable

/** The title of a page of the book requests, and where its back arrow goes. */
@Immutable
internal class RequestsBar(
    val title: String,
    val onBack: () -> Unit,
)
