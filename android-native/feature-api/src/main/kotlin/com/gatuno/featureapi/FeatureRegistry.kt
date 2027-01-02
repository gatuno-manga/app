package com.gatuno.featureapi

import androidx.compose.runtime.Composable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.slot.FeatureSlot
import java.util.ServiceLoader

/**
 * Every [FeatureEntry] found on the classpath, validated once at load time.
 *
 * A duplicate or malformed id fails fast with [IllegalArgumentException]: it is a build
 * mistake, not something to recover from at runtime. Two entries answering for the same
 * destination or slot fail with [IllegalStateException] for the same reason.
 */
class FeatureRegistry(
    entries: Iterable<FeatureEntry>,
) {
    val entries: List<FeatureEntry> = entries.sortedBy { it.id }

    init {
        val ids = this.entries.map { it.id }
        require(ids.all(KEBAB_CASE::matches)) { "Feature ids must be kebab-case: $ids" }
        require(ids.distinct().size == ids.size) { "Duplicate feature ids: $ids" }
    }

    val ids: List<String> get() = entries.map { it.id }

    /** The screen of [destination], or `null` when no entry owns it; fails when two do. */
    fun screen(destination: Destination): FeatureScreen? = single("destination $destination") { it.screen(destination) }

    /** The composable of [slot], or `null` when no entry fills it; fails when two do. */
    fun slot(slot: FeatureSlot): (@Composable (Core) -> Unit)? = single("slot $slot") { it.slot(slot) }

    private fun <T : Any> single(
        what: String,
        answer: (FeatureEntry) -> T?,
    ): T? {
        val owners = entries.mapNotNull { entry -> answer(entry)?.let { entry.id to it } }
        check(owners.size <= 1) { "More than one feature answers for $what: ${owners.map { it.first }}" }
        return owners.singleOrNull()?.second
    }

    companion object {
        private val KEBAB_CASE = Regex("[a-z0-9]+(-[a-z0-9]+)*")

        /** Discovers the entries registered by the feature modules on the classpath. */
        fun load(): FeatureRegistry =
            FeatureRegistry(
                ServiceLoader.load(FeatureEntry::class.java, FeatureEntry::class.java.classLoader),
            )
    }
}
