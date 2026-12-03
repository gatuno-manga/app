package com.gatuno.detekt

import org.jetbrains.kotlin.psi.KtNamedFunction

internal fun KtNamedFunction.isComposable(): Boolean =
    annotationEntries.any { it.shortName?.asString() == "Composable" }
