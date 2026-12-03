package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression

/**
 * No literal colors outside the theme package (#352): `Color(0xFF...)`,
 * `Color.Red`, `Color.hsv(...)`. Use `MaterialTheme.colorScheme` or the Gatuno
 * color extension. `Color.Transparent` and `Color.Unspecified` carry no hue and
 * stay allowed. Matching is by name (no type resolution), so a class that is
 * not `androidx.compose.ui.graphics.Color` but is named `Color` is flagged too;
 * suppress that case. `@Preview` functions are not exempt.
 */
class HardcodedColor(config: Config = Config.empty) :
    DesignSystemRule(config, "HardcodedColor", "A literal Color outside the theme package.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        // `Color.hsv(...)` is reported by the dot-qualified visit, not here.
        if (expression.parent is KtDotQualifiedExpression) return
        if (expression.calleeExpression?.text == COLOR && applies(expression)) {
            flag(expression, "Literal Color(...); use a theme color token.")
        }
    }

    override fun visitDotQualifiedExpression(expression: KtDotQualifiedExpression) {
        super.visitDotQualifiedExpression(expression)
        if (expression.receiverExpression.text != COLOR || !applies(expression)) return
        val selector = expression.selectorExpression
        val member = (selector as? KtCallExpression)?.calleeExpression?.text ?: selector?.text
        if (member !in NEUTRAL) flag(expression, "Literal Color.$member; use a theme color token.")
    }

    private fun applies(element: org.jetbrains.kotlin.com.intellij.psi.PsiElement) =
        !element.isInThemePackage() && !element.isInTestSource()

    private companion object {
        const val COLOR = "Color"
        val NEUTRAL = setOf("Transparent", "Unspecified")
    }
}
