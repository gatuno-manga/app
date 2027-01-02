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
 * flag shows its letters. It says nothing: the row names the language when it matters.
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
        Image(painterResource(flag.row), contentDescription = null, modifier.size(FlagSize).clip(FlagShape))
    }
}

/**
 * The flag of `Core/Atom/Livro/Capa` ("book-origin-flag"): the language [code] the book was first
 * written in, over its cover, with the name of the language for a screen reader. A language with no
 * flag draws nothing.
 */
@Composable
internal fun OriginFlag(
    code: String,
    modifier: Modifier = Modifier,
) {
    val flag = flagOf(code) ?: return
    val locale = LocalConfiguration.current.locales[0]
    val language = Locale.forLanguageTag(code).getDisplayLanguage(locale)
    Image(
        painter = painterResource(flag.cover),
        contentDescription = stringResource(R.string.book_details_original_language, language),
        modifier = modifier.size(OriginFlagSize).clip(OriginFlagShape),
    )
}

private fun lettersOf(code: String): String = code.substringBefore('-').uppercase(Locale.ROOT)

/** A flag the app draws: [row] beside a chapter, [cover] over the cover of a book. */
internal enum class Flag(
    @DrawableRes val row: Int,
    @DrawableRes val cover: Int,
) {
    Brazil(R.drawable.book_details_flag_pt_br, R.drawable.book_details_origin_flag_pt_br),
    English(R.drawable.book_details_flag_en, R.drawable.book_details_origin_flag_en),
    Spain(R.drawable.book_details_flag_es, R.drawable.book_details_origin_flag_es),
    Japan(R.drawable.book_details_flag_ja, R.drawable.book_details_origin_flag_ja),
    SouthKorea(R.drawable.book_details_flag_ko, R.drawable.book_details_origin_flag_ko),
    China(R.drawable.book_details_flag_zh_cn, R.drawable.book_details_origin_flag_zh_cn),
    Taiwan(R.drawable.book_details_flag_zh_tw, R.drawable.book_details_origin_flag_zh_tw),
    France(R.drawable.book_details_flag_fr, R.drawable.book_details_origin_flag_fr),
    Italy(R.drawable.book_details_flag_it, R.drawable.book_details_origin_flag_it),
    Germany(R.drawable.book_details_flag_de, R.drawable.book_details_origin_flag_de),
    Russia(R.drawable.book_details_flag_ru, R.drawable.book_details_origin_flag_ru),
    Indonesia(R.drawable.book_details_flag_id, R.drawable.book_details_origin_flag_id),
    Thailand(R.drawable.book_details_flag_th, R.drawable.book_details_origin_flag_th),
    Vietnam(R.drawable.book_details_flag_vi, R.drawable.book_details_origin_flag_vi),
}

/** The languages with one flag, whatever the country of the tag. "in" is how Java may write "id". */
private val FlagOfLanguage =
    mapOf(
        "en" to Flag.English,
        "es" to Flag.Spain,
        "ja" to Flag.Japan,
        "ko" to Flag.SouthKorea,
        "fr" to Flag.France,
        "it" to Flag.Italy,
        "de" to Flag.Germany,
        "ru" to Flag.Russia,
        "id" to Flag.Indonesia,
        "in" to Flag.Indonesia,
        "th" to Flag.Thailand,
        "vi" to Flag.Vietnam,
    )

/** Portuguese of Portugal is not under the flag of Brazil: it has none. */
internal fun flagOf(code: String): Flag? {
    val locale = Locale.forLanguageTag(code)
    return when (locale.language) {
        "pt" -> Flag.Brazil.takeIf { locale.country != "PT" }
        "zh" -> chineseFlagOf(locale)
        else -> FlagOfLanguage[locale.language]
    }
}

/**
 * The country of the tag decides, and without one its script. Chinese of another place, as of Hong
 * Kong or Singapore, has no flag.
 */
private fun chineseFlagOf(locale: Locale): Flag? =
    when (locale.country) {
        "CN" -> Flag.China
        "TW" -> Flag.Taiwan
        "" -> if (locale.script == "Hant") Flag.Taiwan else Flag.China
        else -> null
    }
