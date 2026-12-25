package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression
import org.jetbrains.kotlin.psi.KtExpression
import org.jetbrains.kotlin.psi.KtFile
import org.jetbrains.kotlin.psi.KtNameReferenceExpression
import org.jetbrains.kotlin.psi.KtParenthesizedExpression
import org.jetbrains.kotlin.psi.KtProperty

/**
 * No `SolidColor(Color.Unspecified)` or `SolidColor(Color.Transparent)` (#818). The tint of an icon
 * replaces the colour of its paths and keeps their alpha, which is zero for both, so a vector
 * painted with one does not show on a device while every test of its semantics passes. Paint it
 * with an opaque colour, such as `Color.Black`.
 *
 * Matching is by name (no type resolution). The colour is found under an import alias, imported
 * by its own name, or behind a property of the same file; one that a function or another file
 * answers is not. Test sources are exempt.
 */
class InvisibleVectorInk(config: Config = Config.empty) :
    DesignSystemRule(config, "InvisibleVectorInk", "A vector painted with a colour that has no alpha.") {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.isInTestSource()) return
        val file = expression.containingKtFile
        if (expression.calleeExpression?.text !in file.namesOf(SOLID_COLOR)) return
        val color = expression.valueArguments.firstOrNull()?.getArgumentExpression() ?: return
        if (color.isInvisible(file, emptySet())) {
            flag(expression, "A path painted with ${color.text} does not show under a tint; use an opaque colour.")
        }
    }

    /** [seen] holds the properties followed so far, so a property that names itself ends the search. */
    private fun KtExpression.isInvisible(
        file: KtFile,
        seen: Set<KtProperty>,
    ): Boolean =
        when (this) {
            is KtParenthesizedExpression -> expression?.isInvisible(file, seen) == true
            is KtDotQualifiedExpression ->
                selectorExpression?.text in INVISIBLE &&
                    receiverExpression.text.removeSuffix(".Companion").let { it == COLOR || it in file.namesOf(COLOR) }
            is KtNameReferenceExpression ->
                INVISIBLE.any { file.imports("$COLOR.Companion.$it", text) } ||
                    file.propertiesNamed(text).any { it !in seen && it.initializer?.isInvisible(file, seen + it) == true }
            else -> false
        }

    /** The simple name of the class [fqName], and the aliases [this] file imports it under. */
    private fun KtFile.namesOf(fqName: String): Set<String> =
        importDirectives.filter { it.importedFqName?.asString() == fqName }.mapNotNull { it.aliasName }.toSet() +
            fqName.substringAfterLast('.')

    private fun KtFile.imports(
        fqName: String,
        name: String,
    ): Boolean =
        importDirectives.any {
            it.importedFqName?.asString() == fqName && (it.aliasName ?: fqName.substringAfterLast('.')) == name
        }

    private fun KtFile.propertiesNamed(name: String): List<KtProperty> =
        declarations.filterIsInstance<KtProperty>().filter { it.name == name }

    private companion object {
        const val COLOR = "androidx.compose.ui.graphics.Color"
        const val SOLID_COLOR = "androidx.compose.ui.graphics.SolidColor"
        val INVISIBLE = setOf("Unspecified", "Transparent")
    }
}
