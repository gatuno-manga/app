package com.gatuno.detekt

import org.jetbrains.kotlin.com.intellij.psi.PsiElement
import org.jetbrains.kotlin.psi.KtFile

private val TEST_SOURCE_DIRS = listOf("/src/test/kotlin/", "/src/androidTest/")

private fun PsiElement.packageSegments(): List<String> =
    (containingFile as? KtFile)?.packageFqName?.pathSegments()?.map { it.asString() }.orEmpty()

/** True when the file's package has a `theme` segment, where design tokens are defined. */
internal fun PsiElement.isInThemePackage(): Boolean = "theme" in packageSegments()

/** True when the file's package has consecutive `components`, `atoms` segments. */
internal fun PsiElement.isInAtomsPackage(): Boolean =
    packageSegments().windowed(2).any { it == listOf("components", "atoms") }

/**
 * True for unit and instrumented test source sets. Matched on `src/test/kotlin`
 * and `src/androidTest`, not on any `test` directory, so the rule fixtures under
 * `src/test/resources` are still linted.
 */
internal fun PsiElement.isInTestSource(): Boolean {
    val path = containingFile.virtualFile?.path ?: containingFile.originalFile.virtualFile?.path ?: return false
    return TEST_SOURCE_DIRS.any { path.contains(it) }
}
