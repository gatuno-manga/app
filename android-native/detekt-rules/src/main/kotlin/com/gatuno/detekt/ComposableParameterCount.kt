package com.gatuno.detekt

import dev.detekt.api.Finding
import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Rule
import dev.detekt.api.config
import org.jetbrains.kotlin.psi.KtNamedFunction

/**
 * `@Composable` functions take at most [maxParameters] parameters, not counting
 * `modifier` (#331 decision 5). Past that, group the data in a data class or an
 * immutable UI-state holder. The stock `LongParameterList` ignores `@Composable`
 * so the two limits never stack.
 */
class ComposableParameterCount(config: Config = Config.empty) : Rule(config, "A @Composable takes too many parameters.") {
    private val maxParameters: Int by config(4)

    override fun visitNamedFunction(function: KtNamedFunction) {
        super.visitNamedFunction(function)
        if (!function.isComposable()) return
        val counted = function.valueParameters.count { it.name != MODIFIER }
        if (counted > maxParameters) {
            report(
                Finding(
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
