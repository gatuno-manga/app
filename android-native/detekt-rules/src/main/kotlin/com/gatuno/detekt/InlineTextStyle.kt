package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression

/**
 * No `TextStyle(...)` built outside the theme package (#352): take styles from
 * `MaterialTheme.typography` and adjust them with `copy`. Matched by name.
 */
class InlineTextStyle(config: Config = Config.empty) :
    DesignSystemRule(config, "InlineTextStyle", "A TextStyle built outside the theme package.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.calleeExpression?.text == "TextStyle" &&
            !expression.isInThemePackage() &&
            !expression.isInTestSource()
        ) {
            flag(expression, "Inline TextStyle(...); use a MaterialTheme.typography style.")
        }
    }
}
