package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression

/**
 * A `clickable`, `combinedClickable`, `toggleable` or `selectable` modifier
 * says what it does to TalkBack only through `onClickLabel`, a `Role`, or a
 * `semantics {}` in the same chain (#352). Atoms own that wiring and are exempt.
 * Arguments are checked by name, plus a positional `Role.X`; a `role` passed
 * through a variable positionally is not seen, so pass it by name.
 */
class MissingClickSemantics(config: Config = Config.empty) :
    DesignSystemRule(config, "MissingClickSemantics", "A click modifier with no label, role or semantics.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.calleeExpression?.text !in CLICK_MODIFIERS) return
        if (expression.isInAtomsPackage() || expression.isInTestSource()) return
        if (!hasSemantics(expression)) {
            flag(expression, "${expression.calleeExpression?.text} without onClickLabel, role or semantics.")
        }
    }

    private fun hasSemantics(call: KtCallExpression): Boolean {
        val described =
            call.valueArguments.any {
                it.getArgumentName()?.asName?.asString() in SEMANTIC_ARGS ||
                    it.getArgumentExpression()?.text?.startsWith("Role.") == true
            }
        return described || chainOf(call).callsNamed("semantics", "clearAndSetSemantics").isNotEmpty()
    }

    private companion object {
        val SEMANTIC_ARGS = setOf("onClickLabel", "role", "onLongClickLabel")
    }
}
