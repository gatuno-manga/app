package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.CodeSmell
import io.gitlab.arturbosch.detekt.api.Config
import io.gitlab.arturbosch.detekt.api.Debt
import io.gitlab.arturbosch.detekt.api.Entity
import io.gitlab.arturbosch.detekt.api.Issue
import io.gitlab.arturbosch.detekt.api.Rule
import io.gitlab.arturbosch.detekt.api.Severity
import org.jetbrains.kotlin.com.intellij.psi.PsiElement

/** Shared shell of the design-system rules: one maintainability issue, one `flag` helper. */
abstract class DesignSystemRule(
    config: Config,
    id: String,
    description: String,
) : Rule(config) {
    override val issue =
        Issue(id = id, severity = Severity.Maintainability, description = description, debt = Debt.FIVE_MINS)

    protected fun flag(
        element: PsiElement,
        message: String,
    ) = report(CodeSmell(issue, Entity.from(element), message))
}
