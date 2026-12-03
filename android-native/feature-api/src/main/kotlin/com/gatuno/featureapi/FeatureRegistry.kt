package com.gatuno.featureapi

import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import java.util.ServiceLoader

/**
 * Every [FeatureEntry] found on the classpath, validated once at load time.
 *
 * A duplicate or malformed id fails fast with [IllegalArgumentException]: it is a build
 * mistake, not something to recover from at runtime.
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

    val settingsRows: List<SettingsRow> get() = entries.flatMap { it.settingsRows }

    /** Adds every feature's destinations to [builder]. */
    fun registerRoutes(
        builder: NavGraphBuilder,
        navController: NavController,
    ) {
        entries.forEach { with(it) { builder.registerRoutes(navController) } }
    }

    /** Wipes every feature, continuing past failures, and reports the first one (as the Rust core does). */
    fun wipeAll(): Result<Unit> =
        entries
            .map { it.wipe() }
            .firstOrNull { it.isFailure } ?: Result.success(Unit)

    companion object {
        private val KEBAB_CASE = Regex("[a-z0-9]+(-[a-z0-9]+)*")

        /** Discovers the entries registered by the feature modules on the classpath. */
        fun load(): FeatureRegistry =
            FeatureRegistry(
                ServiceLoader.load(FeatureEntry::class.java, FeatureEntry::class.java.classLoader),
            )
    }
}
