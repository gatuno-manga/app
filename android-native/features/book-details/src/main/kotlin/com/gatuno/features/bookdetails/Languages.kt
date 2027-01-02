package com.gatuno.features.bookdetails

import com.gatuno.core.ffi.BookDetailsContent
import java.util.Locale

/** The one language listed, as a sentence names it; null when every one is. */
internal fun BookDetailsContent.listedLanguage(locale: Locale): String? = language?.let { inSentence(it, locale) }

/** The language the count of chapters read is of, as a sentence names it; null when it is not named. */
internal fun BookDetailsContent.countedLanguage(locale: Locale): String? = readLanguage?.let { inSentence(it, locale) }

private fun BookDetailsContent.inSentence(
    code: String,
    locale: Locale,
): String = languageInSentence(code, languages.map { it.code }, locale)

/**
 * The name of the language [code] in the language of the app, as a title: "Português (Brasil)". A code
 * the app does not know stays as it is.
 */
internal fun languageTitle(
    code: String,
    locale: Locale,
): String {
    val tag = Locale.forLanguageTag(code)
    if (!knows(tag, locale)) return code
    return tag.getDisplayName(locale).replaceFirstChar { it.titlecase(locale) }
}

/**
 * The name inside a sentence, as in "read in português": the language alone, or with its country when
 * [others] has another of the same language, which the language alone would not tell apart.
 */
internal fun languageInSentence(
    code: String,
    others: List<String>,
    locale: Locale,
): String {
    val tag = Locale.forLanguageTag(code)
    if (!knows(tag, locale)) return code
    val shared = others.any { it != code && Locale.forLanguageTag(it).language == tag.language }
    return if (shared) tag.getDisplayName(locale) else tag.getDisplayLanguage(locale)
}

/** Java answers the code itself, or nothing, for a language it has no name of. */
private fun knows(
    tag: Locale,
    locale: Locale,
): Boolean {
    val name = tag.getDisplayLanguage(locale)
    return name.isNotEmpty() && !name.equals(tag.language, ignoreCase = true)
}
