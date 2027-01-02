package com.gatuno.detekt

import dev.detekt.tooling.api.AnalysisMode
import dev.detekt.tooling.api.DetektProvider
import dev.detekt.tooling.api.IssuesFound
import dev.detekt.tooling.api.spec.ProcessingSpec
import java.nio.file.Path
import java.nio.file.Paths

/**
 * Runs the real detekt engine, with the app build's `detekt.yml` and `typed.yml` and the same
 * plugins (this module's rules and compose-rules), over one fixture file and
 * returns the ids of the rules that fired.
 */
internal object FixtureLinter {
    private val config: Path = Paths.get(System.getProperty("gatuno.detekt.config"))
    private val typedConfig: Path = Paths.get(System.getProperty("gatuno.detekt.typedConfig"))
    private val fixtures: Path = Paths.get(System.getProperty("gatuno.detekt.fixtures"))

    fun ruleIds(
        fixture: String,
        config: Path = this.config,
    ): Set<String> {
        val spec =
            ProcessingSpec {
                project {
                    inputPaths = listOf(fixtures.resolve("$fixture.kt"))
                    // As `typedLint` does: LongParameterList resolves types.
                    analysisMode = AnalysisMode.Full
                }
                config {
                    configPaths = listOf(config, typedConfig)
                    useDefaultConfig = true
                    // The `design` rule set of typed.yml is not on this classpath; the app build
                    // validates both files with every plugin loaded.
                    shouldValidateBeforeAnalysis = false
                }
                logging { debug = false }
            }
        val result = DetektProvider.load().get(spec).run()
        // Findings are an error of the run, but they are still in the container.
        result.error?.takeIf { it !is IssuesFound }?.let { throw IllegalStateException("detekt failed on $fixture", it) }
        return checkNotNull(result.container) { "detekt answered nothing for $fixture" }
            .issues
            .filter { it.suppressReasons.isEmpty() }
            .map { it.ruleInstance.id }
            .toSet()
    }
}
