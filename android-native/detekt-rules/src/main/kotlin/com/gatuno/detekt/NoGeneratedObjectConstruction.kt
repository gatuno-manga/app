package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression
import org.jetbrains.kotlin.psi.KtFile
import org.jetbrains.kotlin.psi.KtImportDirective
import org.jetbrains.kotlin.psi.KtSimpleNameExpression

/**
 * Feature code never constructs a UniFFI object (#586): it gets one from `Core` or from another
 * object, and only `:testing` builds a fake, through the `NoHandle` constructor. Three patterns:
 *
 * - `NoHandle` imported or named outside `android-native/testing/`;
 * - `Core(...)` where `Core` is imported from `com.gatuno.core.ffi` (aliases included), or the
 *   call is qualified with the package, outside `android-native/testing/` and outside the files
 *   in `allowedCoreFiles` (paths relative to the repository root; #564 names its accessor);
 * - a star import of `com.gatuno.core.ffi`, anywhere, so the rule can read the names.
 *
 * Syntactic: no type resolution, so it works on imports, names and file paths.
 */
class NoGeneratedObjectConstruction(config: Config = Config.empty) :
    DesignSystemRule(config, "NoGeneratedObjectConstruction", "Feature code constructs a generated UniFFI object.") {
    private val allowedCoreFiles: List<String> = valueOrDefault("allowedCoreFiles", emptyList())

    override fun visitImportDirective(importDirective: KtImportDirective) {
        super.visitImportDirective(importDirective)
        val path = importDirective.importedFqName?.asString()
        when {
            importDirective.isAllUnder && path == FFI_PACKAGE ->
                flag(importDirective, "Star import of $FFI_PACKAGE; import the generated classes by name.")
            path == "$FFI_PACKAGE.$NO_HANDLE" && !importDirective.isInTestingModule() ->
                flag(importDirective, "$NO_HANDLE is for fakes in :testing; get objects from Core.")
        }
    }

    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        val inImport = generateSequence(expression.parent) { it.parent }.any { it is KtImportDirective }
        if (expression.getReferencedName() == NO_HANDLE && !inImport && !expression.isInTestingModule()) {
            flag(expression, "$NO_HANDLE is for fakes in :testing; get objects from Core.")
        }
    }

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.isInTestingModule() || expression.pathEndsWithAny(allowedCoreFiles)) return
        val name = expression.calleeExpression?.text
        val qualifier = (expression.parent as? KtDotQualifiedExpression)?.takeIf { it.selectorExpression == expression }
        val constructsCore =
            if (qualifier != null) {
                name == CORE && qualifier.receiverExpression.text == FFI_PACKAGE
            } else {
                name != null && name in coreNames(expression.containingFile as? KtFile)
            }
        if (constructsCore) flag(expression, "Core(...) is built only by its accessor; use the Core you are given.")
    }

    /** The names `com.gatuno.core.ffi.Core` is imported as in [file]. */
    private fun coreNames(file: KtFile?): Set<String> =
        file
            ?.importDirectives
            ?.filter { it.importedFqName?.asString() == "$FFI_PACKAGE.$CORE" }
            ?.mapNotNull { it.aliasName ?: CORE }
            .orEmpty()
            .toSet()

    private companion object {
        const val FFI_PACKAGE = "com.gatuno.core.ffi"
        const val CORE = "Core"
        const val NO_HANDLE = "NoHandle"
    }
}
