package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.CodeSmell
import io.gitlab.arturbosch.detekt.api.Config
import io.gitlab.arturbosch.detekt.api.Debt
import io.gitlab.arturbosch.detekt.api.Entity
import io.gitlab.arturbosch.detekt.api.Issue
import io.gitlab.arturbosch.detekt.api.Rule
import io.gitlab.arturbosch.detekt.api.Severity
import io.gitlab.arturbosch.detekt.api.config
import org.jetbrains.kotlin.psi.KtNamedFunction

/**
 * `@Composable` functions take at most [maxParameters] parameters, not counting
 * `modifier` (#331 decision 5). Past that, group the data in a data class or an
 * immutable UI-state holder. The stock `LongParameterList` ignores `@Composable`
 * so the two limits never stack.
 */
class ComposableParameterCount(config: Config = Config.empty) : Rule(config) {
    override val issue =
        Issue(
            id = "ComposableParameterCount",
            severity = Severity.Maintainability,
            description = "A @Composable takes too many parameters.",
            debt = Debt.TWENTY_MINS,
        )

    private val maxParameters: Int by config(4)

    override fun visitNamedFunction(function: KtNamedFunction) {
        super.visitNamedFunction(function)
        if (!function.isComposable()) return
        val counted = function.valueParameters.count { it.name != MODIFIER }
        if (counted > maxParameters) {
            report(
                CodeSmell(
                    issue,
                    Entity.atName(function),
                    "${function.name} has $counted parameters besides `modifier`; the limit is $maxParameters. " +
                        "Group them in a data class or an immutable UI-state holder.",
                ),
            )
        }
    }

    private companion object {
        const val MODIFIER = "modifier"
    }
}
