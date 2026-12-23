package com.gatuno.detekt

import org.jetbrains.kotlin.com.intellij.psi.PsiElement
import org.jetbrains.kotlin.psi.KtClassOrObject
import org.jetbrains.kotlin.psi.KtUserType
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

/**
 * True inside any class, object or companion whose name ends in `ViewModel`
 * (#353), or that extends `ScreenViewModel` whatever its name (#587): a screen's ViewModel
 * called `BookScreen`, or an object expression of the base class, is no way round the bans.
 * Any enclosing one counts, so a companion, a nested class or an object
 * expression inside a ViewModel is covered. Top-level extension functions on a
 * ViewModel are not.
 */
internal fun PsiElement.isInViewModel(): Boolean {
    var node: PsiElement? = parent
    while (node != null) {
        if (node is KtClassOrObject && node.isViewModelClass()) return true
        node = node.parent
    }
    return false
}

private fun KtClassOrObject.isViewModelClass(): Boolean =
    name?.endsWith("ViewModel") == true ||
        superTypeListEntries.any { (it.typeReference?.typeElement as? KtUserType)?.referencedName == "ScreenViewModel" }

private fun PsiElement.filePath(): String =
    containingFile.virtualFile?.path ?: containingFile.originalFile.virtualFile?.path ?: ""

/** True for files of the `:testing` module, the only place a fake of a generated object is built. */
internal fun PsiElement.isInTestingModule(): Boolean = filePath().contains("/android-native/testing/")

/** True for files of a feature module, under `android-native/features/`, tests included. */
internal fun PsiElement.isInFeatureModule(): Boolean = filePath().contains("/android-native/features/")

/** True when the file's path ends with one of [suffixes] (a path relative to the repository root). */
internal fun PsiElement.pathEndsWithAny(suffixes: List<String>): Boolean = suffixes.any { filePath().endsWith(it) }
