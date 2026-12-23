package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtFile
import org.jetbrains.kotlin.psi.KtImportDirective
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

/**
 * Nothing blocks a thread on the `Core` accessor (#564): the first call builds `Core`, which
 * takes as long as a migration does, and a callback of the config record that blocked on it
 * would wait for itself. Two patterns, outside test source sets:
 *
 * - a `runBlocking` call whose arguments name the accessor function, by its own name or by
 *   the alias the file imports it under; a member of that name counts, so the shell's
 *   `CoreStart.awaitCore()` is covered;
 * - a file that imports both `kotlinx.coroutines.runBlocking` and the accessor, each by name
 *   or through a star import of its package.
 *
 * `accessors` holds the fully qualified name of the accessor function. Syntactic: no type
 * resolution, so any function with the accessor's name counts as the accessor.
 */
class NoBlockingOnCoreAccessor(config: Config = Config.empty) :
    DesignSystemRule(config, "NoBlockingOnCoreAccessor", "Code blocks a thread on the Core accessor.") {
    private val accessors: List<String> = valueOrDefault("accessors", listOf(DEFAULT_ACCESSOR))

    override fun visitKtFile(file: KtFile) {
        super.visitKtFile(file)
        if (file.isInTestSource()) return
        val blocking = file.importOf(listOf(RUN_BLOCKING))
        if (blocking != null && file.importOf(accessors) != null) {
            flag(blocking, "This file imports runBlocking and the Core accessor; call the accessor from a coroutine.")
        }
    }

    /** The import of one of [functions]: by name, or a star import of its package. */
    private fun KtFile.importOf(functions: List<String>): KtImportDirective? {
        val packages = functions.map { it.substringBeforeLast('.') }
        return importDirectives.firstOrNull { directive ->
            val path = directive.importedFqName?.asString()
            if (directive.isAllUnder) path in packages else path in functions
        }
    }

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val file = expression.containingFile as? KtFile ?: return
        if (expression.isInTestSource() || expression.calleeExpression?.text !in file.namesOf(listOf(RUN_BLOCKING))) return
        val accessorNames = file.namesOf(accessors)
        val named =
            expression.valueArguments
                .flatMap { it.collectDescendantsOfType<KtSimpleNameExpression>() }
                .any { it.getReferencedName() in accessorNames }
        if (named) flag(expression, "runBlocking on the Core accessor; call the accessor from a coroutine.")
    }

    /** The names [functions] go by in this file: their own, and each alias they are imported under. */
    private fun KtFile.namesOf(functions: List<String>): Set<String> {
        val aliases = importDirectives.filter { it.importedFqName?.asString() in functions }.mapNotNull { it.aliasName }
        return functions.map { it.substringAfterLast('.') }.toSet() + aliases
    }

    private companion object {
        const val RUN_BLOCKING = "kotlinx.coroutines.runBlocking"
        const val DEFAULT_ACCESSOR = "com.gatuno.core.start.awaitCore"
    }
}
