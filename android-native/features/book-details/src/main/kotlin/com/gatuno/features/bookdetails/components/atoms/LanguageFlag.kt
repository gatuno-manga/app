package com.gatuno.features.bookdetails.components.atoms

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.features.bookdetails.R
import java.util.Locale

private val FlagSize = 16.dp
private val FlagShape = RoundedCornerShape(2.dp)
private val OriginFlagSize = DpSize(28.dp, 20.dp)
private val OriginFlagShape = RoundedCornerShape(4.dp)

/**
 * `Core/Atom/Bandeira`: the language of a chapter, [code] as the server names it. A language with no
 * flag in the design shows its letters. It says nothing: the row names the language when it matters.
 */
@Composable
internal fun LanguageFlag(
    code: String,
    modifier: Modifier = Modifier,
) {
    val flag = flagOf(code)
    if (flag == null) {
        Text(
            text = lettersOf(code),
            modifier = modifier.clearAndSetSemantics {},
            style = MaterialTheme.typography.labelSmall,
            maxLines = 1,
        )
    } else {
        Image(painterResource(flag), contentDescription = null, modifier.size(FlagSize).clip(FlagShape))
    }
}

/**
 * The flag of `Core/Atom/Livro/Capa` ("book-origin-flag"): the language [code] the book was first
 * written in, over its cover, with the name of the language for a screen reader. A language with no
 * flag in the design draws nothing.
 */
@Composable
internal fun OriginFlag(
    code: String,
    modifier: Modifier = Modifier,
) {
    val flag = originFlagOf(code) ?: return
    val locale = LocalConfiguration.current.locales[0]
    val language = Locale.forLanguageTag(code).getDisplayLanguage(locale)
    Image(
        painter = painterResource(flag),
        contentDescription = stringResource(R.string.book_details_original_language, language),
        modifier = modifier.size(OriginFlagSize).clip(OriginFlagShape),
    )
}

@DrawableRes
private fun originFlagOf(code: String): Int? =
    when (flagOf(code)) {
        R.drawable.book_details_flag_pt_br -> R.drawable.book_details_origin_flag_pt_br
        R.drawable.book_details_flag_en -> R.drawable.book_details_origin_flag_en
        R.drawable.book_details_flag_es -> R.drawable.book_details_origin_flag_es
        R.drawable.book_details_flag_ja -> R.drawable.book_details_origin_flag_ja
        else -> null
    }

private fun lettersOf(code: String): String = code.substringBefore('-').uppercase(Locale.ROOT)

/** Portuguese of Portugal is not under the flag of Brazil: it has none in the design. */
@DrawableRes
private fun flagOf(code: String): Int? {
    val locale = Locale.forLanguageTag(code)
    return when (locale.language) {
        "pt" -> R.drawable.book_details_flag_pt_br.takeIf { locale.country != "PT" }
        "en" -> R.drawable.book_details_flag_en
        "es" -> R.drawable.book_details_flag_es
        "ja" -> R.drawable.book_details_flag_ja
        else -> null
    }
}
