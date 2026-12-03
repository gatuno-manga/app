package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtFile
import org.jetbrains.kotlin.psi.KtNullableType
import org.jetbrains.kotlin.psi.KtProperty
import org.jetbrains.kotlin.psi.KtQualifiedExpression
import org.jetbrains.kotlin.psi.KtTypeReference
import org.jetbrains.kotlin.psi.KtUserType
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

/**
 * A ViewModel property holding a mutable flow or collection of a Rust domain
 * type (#331 decision 3): Rust owns the data, Kotlin keeps presentation state.
 * `MutableStateFlow<UiState>` is fine; `MutableStateFlow<Book>` and
 * `mutableListOf<List<Book>>()` are not.
 *
 * Syntactic, so deliberately narrow: member and companion properties only (not
 * locals), explicit type references only (the declared type and the call's type
 * arguments, through nested and nullable types; `MutableStateFlow(book)` is not
 * seen), and a type is a domain type only through an explicit import or a fully
 * qualified name under a `domainPackages` entry (equal, or followed by `.`, so
 * `com.gatuno.core` does not match `com.gatuno.coreui`). Star imports are not
 * followed. One report per property.
 */
class NoMutableDomainStateInViewModel(config: Config = Config.empty) :
    DesignSystemRule(config, "NoMutableDomainStateInViewModel", "A ViewModel holds mutable Rust domain data.") {
    private val domainPackages: List<String> = valueOrDefault("domainPackages", listOf("uniffi.gatuno", "com.gatuno.core"))

    override fun visitProperty(property: KtProperty) {
        super.visitProperty(property)
        if (property.isLocal || !property.isInViewModel() || property.isInTestSource()) return
        val domainType = typeArgumentRoots(property).flatMap { it.collectDescendantsOfType<KtUserType>() }.firstOrNull(::isDomain)
        if (domainType != null) {
            flag(property, "`${property.name}` holds mutable ${domainType.text}; keep presentation state only (#331 decision 3).")
        }
    }

    /** Type references inside the type arguments of every mutable type the property names. */
    private fun typeArgumentRoots(property: KtProperty): List<KtTypeReference> {
        val declared = property.typeReference?.let(::userType)?.takeIf { it.referencedName in MUTABLE }
        val initializer = (property.initializer ?: property.delegateExpression)?.let { it as? KtQualifiedExpression }?.selectorExpression
            ?: property.initializer ?: property.delegateExpression
        val call = (initializer as? KtCallExpression)?.takeIf { it.calleeExpression?.text in MUTABLE }
        return listOfNotNull(declared?.typeArguments, call?.typeArguments).flatten().mapNotNull { it.typeReference }
    }

    private fun userType(ref: KtTypeReference): KtUserType? =
        when (val element = ref.typeElement) {
            is KtNullableType -> element.innerType as? KtUserType
            is KtUserType -> element
            else -> null
        }

    private fun isDomain(type: KtUserType): Boolean {
        val name = type.referencedName ?: return false
        val qualifier = generateSequence(type.qualifier) { it.qualifier }.toList().reversed().mapNotNull { it.referencedName }
        val fqName =
            if (qualifier.isNotEmpty()) {
                (qualifier + name).joinToString(".")
            } else {
                importedName(type.containingFile as? KtFile, name) ?: return false
            }
        return domainPackages.any { fqName.startsWith("$it.") }
    }

    private fun importedName(
        file: KtFile?,
        name: String,
    ): String? =
        file?.importDirectives?.firstOrNull { !it.isAllUnder && (it.aliasName ?: it.importedFqName?.shortName()?.asString()) == name }
            ?.importedFqName?.asString()

    private companion object {
        val MUTABLE =
            setOf(
                "MutableStateFlow", "MutableSharedFlow", "MutableLiveData",
                "MutableList", "MutableSet", "MutableMap",
                "mutableListOf", "mutableSetOf", "mutableMapOf",
                "ArrayList", "HashMap", "HashSet", "LinkedHashMap", "LinkedHashSet",
                "mutableStateListOf", "mutableStateMapOf",
            )
    }
}
