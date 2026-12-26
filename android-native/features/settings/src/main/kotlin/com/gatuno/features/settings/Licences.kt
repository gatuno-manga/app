package com.gatuno.features.settings

import android.content.res.Resources
import androidx.compose.runtime.Immutable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import kotlin.coroutines.CoroutineContext

/** What a licence is about; the names are those of the groups `tool/licences.py` writes. */
enum class LicenceGroup(
    internal val key: String,
) {
    /** The fonts and the icons. */
    Assets("asset"),

    /** The Maven modules in the APK. */
    Android("android"),

    /** The crates in the Rust core. */
    Rust("rust"),
}

/** One piece of software the app ships, with the name and the [texts] of its licence. */
@Immutable
data class Licence(
    val group: LicenceGroup,
    val name: String,
    /** Empty for a font or an icon set, which has none. */
    val version: String,
    val licence: String,
    /** Where its source is; empty when its build file does not say. */
    val source: String,
    /** Usually one; a dependency can hold code under more than one licence. */
    val texts: List<String>,
)

/** Every licence, in the order of [LicenceGroup] and by name in each. */
@Immutable
class Licences(
    val entries: List<Licence>,
)

/** Where the page reads the licences. A test replaces it. */
fun interface LicenceSource {
    suspend fun read(): Licences
}

/** The licences of the release build, which `just licences-gen` writes. Read and parsed in [io]: over 150 kB. */
internal class PackagedLicences(
    private val resources: Resources,
    private val io: CoroutineContext = Dispatchers.IO,
) : LicenceSource {
    override suspend fun read(): Licences =
        withContext(io) {
            parse(resources.openRawResource(R.raw.licences).bufferedReader().use { it.readText() })
        }

    private fun parse(content: String): Licences {
        val file = JSONObject(content)
        // Most entries share one text, so it is held once.
        val texts = file.getJSONArray("texts").let { array -> List(array.length(), array::getString) }
        val entries = file.getJSONArray("entries")
        return Licences(List(entries.length()) { licence(entries.getJSONObject(it), texts) })
    }

    private fun licence(
        entry: JSONObject,
        texts: List<String>,
    ) = Licence(
        group = LicenceGroup.entries.first { it.key == entry.getString("group") },
        name = entry.getString("name"),
        version = entry.getString("version"),
        licence = entry.getString("licence"),
        source = entry.getString("source"),
        texts = entry.getJSONArray("texts").numbers().map(texts::get),
    )

    private fun JSONArray.numbers(): List<Int> = List(length(), ::getInt)
}
