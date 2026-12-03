package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression

/**
 * A clickable chain sized below 48.dp by a literal (#352): `size`, `requiredSize`,
 * `width`, `height`, `requiredWidth`, `requiredHeight` or the `min*` arguments of
 * `sizeIn` / `defaultMinSize`. `minimumInteractiveComponentSize()` in the chain
 * restores the 48.dp target and exempts it. Computed sizes (`size(x.dp)`,
 * `size(someDp)`) are not seen. Atoms are exempt.
 */
class SmallTapTarget(config: Config = Config.empty) :
    DesignSystemRule(config, "SmallTapTarget", "A clickable sized below 48.dp.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.calleeExpression?.text !in CLICK_MODIFIERS) return
        if (expression.isInAtomsPackage() || expression.isInTestSource()) return
        val chain = chainOf(expression)
        // One report per chain, even with two click modifiers.
        if (chain.callsNamed(*CLICK_MODIFIERS.toTypedArray()).first() != expression) return
        if (chain.callsNamed("minimumInteractiveComponentSize").isNotEmpty()) return
        chain.callsNamed(*SIZING).forEach { sizing ->
            if (sizing.valueArguments.any { smallDp(it.getArgumentName()?.asName?.asString(), it.getArgumentExpression()?.text) }) {
                flag(sizing, "${sizing.calleeExpression?.text} makes a click target smaller than 48.dp.")
            }
        }
    }

    private fun smallDp(
        argName: String?,
        text: String?,
    ): Boolean {
        if (argName?.startsWith("max") == true) return false
        val value = text?.let { DP_LITERAL.matchEntire(it.trim()) }?.groupValues?.get(1)?.toDoubleOrNull()
        return value != null && value < MIN_TARGET
    }

    private companion object {
        const val MIN_TARGET = 48.0
        val DP_LITERAL = Regex("""(\d+(?:\.\d+)?)f?\.dp""")
        val SIZING =
            arrayOf("size", "requiredSize", "width", "height", "requiredWidth", "requiredHeight", "sizeIn", "defaultMinSize")
    }
}
