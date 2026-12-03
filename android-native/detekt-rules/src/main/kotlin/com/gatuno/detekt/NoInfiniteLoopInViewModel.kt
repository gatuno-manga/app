package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtDoWhileExpression
import org.jetbrains.kotlin.psi.KtExpression
import org.jetbrains.kotlin.psi.KtWhileExpression

/**
 * `while (true)` and `do { } while (true)` in a ViewModel (#331 decision 3): a
 * polling loop is Rust's job. Only the literal `true` is seen, so
 * `while (isActive)` is not flagged.
 */
class NoInfiniteLoopInViewModel(config: Config = Config.empty) :
    DesignSystemRule(config, "NoInfiniteLoopInViewModel", "A ViewModel loops forever.") {
    override fun visitWhileExpression(expression: KtWhileExpression) {
        super.visitWhileExpression(expression)
        check(expression, expression.condition)
    }

    override fun visitDoWhileExpression(expression: KtDoWhileExpression) {
        super.visitDoWhileExpression(expression)
        check(expression, expression.condition)
    }

    private fun check(
        loop: KtExpression,
        condition: KtExpression?,
    ) {
        if (condition?.text == "true" && loop.isInViewModel() && !loop.isInTestSource()) {
            flag(loop, "A `true` loop is polling; Rust owns it (#331 decision 3).")
        }
    }
}
