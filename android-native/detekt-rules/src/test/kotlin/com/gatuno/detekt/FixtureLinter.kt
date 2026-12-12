package com.gatuno.detekt

import io.github.detekt.tooling.api.DetektProvider
import io.github.detekt.tooling.api.MaxIssuesReached
import io.gitlab.arturbosch.detekt.api.UnstableApi
import io.github.detekt.tooling.api.spec.ProcessingSpec
import java.nio.file.Path
import java.nio.file.Paths

/**
 * Runs the real detekt engine, with the app build's `detekt.yml` and the same
 * plugins (this module's rules and compose-rules), over one fixture file and
 * returns the ids of the rules that fired.
 */
@OptIn(UnstableApi::class)
internal object FixtureLinter {
    private val config: Path = Paths.get(System.getProperty("gatuno.detekt.config"))
    private val fixtures: Path = Paths.get(System.getProperty("gatuno.detekt.fixtures"))

    fun ruleIds(
        fixture: String,
        config: Path = this.config,
    ): Set<String> {
        val spec =
            ProcessingSpec {
                project { inputPaths = listOf(fixtures.resolve("$fixture.kt")) }
                config {
                    configPaths = listOf(config)
                    useDefaultConfig = true
                }
                logging { debug = false }
            }
        val result = DetektProvider.load().get(spec).run()
        // `maxIssues: 0` makes any finding an error, but the findings are still in the container.
        result.error?.takeIf { it !is MaxIssuesReached }?.let { throw IllegalStateException("detekt failed on $fixture", it) }
        return result.container
            ?.findings
            ?.values
            ?.flatten()
            ?.map { it.id }
            ?.toSet()
            .orEmpty()
    }
}
