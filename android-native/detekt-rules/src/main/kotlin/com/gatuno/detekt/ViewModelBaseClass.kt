package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtClassOrObject
import org.jetbrains.kotlin.psi.KtFile
import org.jetbrains.kotlin.psi.KtTypeAlias
import org.jetbrains.kotlin.psi.KtUserType

/**
 * A class of a feature module never extends `ViewModel` or `AndroidViewModel` of
 * `androidx.lifecycle` itself (#587): the ViewModel of a screen extends `ScreenViewModel` of
 * `:feature-api`, which creates, binds and closes the screen's Rust object. Anything else in a
 * feature that wanted a ViewModel would be state the Rust core should own.
 *
 * It covers every Kotlin file under `android-native/features/`, tests included, and classes,
 * objects and object expressions alike. A supertype is one of the two when it is
 *
 * - named by the name the file imports it under (its own, or an alias);
 * - named `ViewModel` or `AndroidViewModel` in a file with a star import of `androidx.lifecycle`;
 * - written with the package: `androidx.lifecycle.ViewModel()`.
 *
 * A type alias of either class declared in a feature module is flagged too. Syntactic: no type
 * resolution, so it works on names, imports and file paths; an alias declared outside the features
 * is not followed.
 */
class ViewModelBaseClass(config: Config = Config.empty) :
    DesignSystemRule(config, "ViewModelBaseClass", "A feature class extends ViewModel instead of ScreenViewModel.") {
    override fun visitClassOrObject(classOrObject: KtClassOrObject) {
        super.visitClassOrObject(classOrObject)
        if (!classOrObject.isInFeatureModule()) return
        val banned = bannedNames(classOrObject.containingFile as? KtFile)
        classOrObject.superTypeListEntries
            .mapNotNull { it.typeReference?.typeElement as? KtUserType }
            .filter { it.isBanned(banned) }
            .forEach { flag(it, "${it.text} as a supertype; a screen's ViewModel extends ScreenViewModel (#587).") }
    }

    /** `typealias Base = ViewModel` would hide the supertype from [visitClassOrObject]. */
    override fun visitTypeAlias(typeAlias: KtTypeAlias) {
        super.visitTypeAlias(typeAlias)
        if (!typeAlias.isInFeatureModule()) return
        val target = typeAlias.getTypeReference()?.typeElement as? KtUserType ?: return
        if (target.isBanned(bannedNames(typeAlias.containingFile as? KtFile))) {
            flag(target, "A type alias of ${target.text} hides the supertype; extend ScreenViewModel (#587).")
        }
    }

    private fun KtUserType.isBanned(names: Set<String>): Boolean {
        val qualifier = qualifier?.text
        return if (qualifier == null) referencedName in names else "$qualifier.$referencedName" in BANNED
    }

    /** The names the two classes go by in [file] when written with no package. */
    private fun bannedNames(file: KtFile?): Set<String> {
        val imports = file?.importDirectives.orEmpty()
        val byName =
            imports
                .filter { !it.isAllUnder && it.importedFqName?.asString() in BANNED }
                .mapNotNull { it.aliasName ?: it.importedFqName?.shortName()?.asString() }
        val star = imports.any { it.isAllUnder && it.importedFqName?.asString() == LIFECYCLE }
        return byName.toSet() + if (star) BANNED.map { it.substringAfterLast('.') } else emptyList()
    }

    private companion object {
        const val LIFECYCLE = "androidx.lifecycle"
        val BANNED = setOf("$LIFECYCLE.ViewModel", "$LIFECYCLE.AndroidViewModel")
    }
}
