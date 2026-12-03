package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.CodeSmell
import io.gitlab.arturbosch.detekt.api.Config
import io.gitlab.arturbosch.detekt.api.Debt
import io.gitlab.arturbosch.detekt.api.Entity
import io.gitlab.arturbosch.detekt.api.Issue
import io.gitlab.arturbosch.detekt.api.Rule
import io.gitlab.arturbosch.detekt.api.Severity
import org.jetbrains.kotlin.lexer.KtTokens
import org.jetbrains.kotlin.psi.KtNamedFunction

/**
 * No `Boolean` parameters on named functions (#331 decision 5): a flag at the
 * call site says nothing, so use an enum or two functions.
 *
 * Out of scope on purpose: `@Composable` functions (`enabled: Boolean` is how
 * Compose APIs are shaped), `override`s (the signature is not ours to change),
 * function-type parameters, typealiases of Boolean (matched by name only), and constructors and data-class properties (the
 * rule only visits named functions).
 */
class NoBooleanParameter(config: Config = Config.empty) : Rule(config) {
    override val issue =
        Issue(
            id = "NoBooleanParameter",
            severity = Severity.Maintainability,
            description = "A function takes a Boolean parameter.",
            debt = Debt.TWENTY_MINS,
        )

    override fun visitNamedFunction(function: KtNamedFunction) {
        super.visitNamedFunction(function)
        if (function.isComposable() || function.hasModifier(KtTokens.OVERRIDE_KEYWORD)) return
        function.valueParameters
            .filter { it.typeReference?.text?.trim() in BOOLEAN_TYPES }
            .forEach {
                report(
                    CodeSmell(
                        issue,
                        Entity.from(it),
                        "Parameter `${it.name}` of ${function.name} is a Boolean; use an enum or two functions.",
                    ),
                )
            }
    }

    private companion object {
        val BOOLEAN_TYPES = setOf("Boolean", "Boolean?", "kotlin.Boolean", "kotlin.Boolean?")
    }
}
