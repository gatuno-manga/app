package com.gatuno.detekt

import com.intellij.psi.PsiElement
import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule

/** Shared shell of the gatuno rules: one description and one `flag` helper. */
abstract class DesignSystemRule(
    config: Config,
    description: String,
) : Rule(config, description) {
    protected fun flag(
        element: PsiElement,
        message: String,
    ) = report(Finding(Entity.from(element), message))
}
