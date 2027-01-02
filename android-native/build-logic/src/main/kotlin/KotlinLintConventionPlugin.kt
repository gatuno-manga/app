import dev.detekt.gradle.Detekt
import dev.detekt.gradle.extensions.DetektExtension
import dev.detekt.gradle.extensions.FailOnSeverity
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.services.BuildService
import org.gradle.api.services.BuildServiceParameters
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.register
import org.gradle.kotlin.dsl.withType
import org.jlleitschuh.gradle.ktlint.KtlintExtension

/**
 * detekt resolves types inside the Gradle daemon. One analysis per core, as Gradle would run them,
 * exhausts the daemon's heap, so the typed tasks take one of these few slots.
 */
abstract class TypedAnalysisSlots : BuildService<BuildServiceParameters.None>

private const val PARALLEL_TYPED_ANALYSES = 2

/** The tasks detekt registers that resolve types: the debug variant and its unit tests. */
private val TYPED_TASKS = listOf("detektDebug", "detektDebugUnitTest")

/**
 * detekt and ktlint with the cosmo limits (#331 decision 5) for a module.
 * Configuration is shared: `config/detekt/detekt.yml` and `.editorconfig`.
 * `kotlinLint` runs both; `ktlintFormat` fixes formatting.
 *
 * `typedLint` runs what resolves types, with `config/detekt/typed.yml`, over the debug and unit
 * test variants: the Compose design rules of jaoppb/tools (#939) and the rules detekt 2 no longer
 * runs on the syntax alone. It compiles what the module depends on, the Rust core included, so it
 * is not part of `kotlinLint`.
 */
class KotlinLintConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("dev.detekt")
        target.pluginManager.apply("org.jlleitschuh.gradle.ktlint")

        target.extensions.configure<DetektExtension> {
            buildUponDefaultConfig.set(true)
            // `maxIssues: 0` of detekt 1: every finding fails the build, whatever its severity.
            failOnSeverity.set(FailOnSeverity.Info)
            config.setFrom(target.rootProject.file("config/detekt/detekt.yml"))
            // The debug source set holds what names a member of the debug bindings only: the
            // sample ViewModel over the probe screen object and the fake of that object (#587).
            source.setFrom("src/main/kotlin", "src/test/kotlin", "src/debug/kotlin")
        }
        target.extensions.configure<KtlintExtension> {
            android.set(true)
            version.set(target.versionString("ktlint"))
            // The token generator (tools/design-tokens) writes `generated/`; its stale check guards it.
            filter { exclude("**/generated/**") }
        }
        target.dependencies {
            add("detektPlugins", "com.gatuno:detekt-rules")
            add("detektPlugins", target.versionCatalog("compose-rules-detekt"))
            add("detektPlugins", target.versionCatalog("design-lints-compose"))
        }
        // detekt's default jvmTarget is lower than the Java level the code compiles to.
        val slots =
            target.gradle.sharedServices.registerIfAbsent("typedAnalysisSlots", TypedAnalysisSlots::class.java) {
                maxParallelUsages.set(PARALLEL_TYPED_ANALYSES)
            }
        target.tasks.withType<Detekt>().configureEach {
            jvmTarget.set("17")
            if (name in TYPED_TASKS) {
                usesService(slots)
                config.setFrom(target.rootProject.file("config/detekt/typed.yml"))
                buildUponDefaultConfig.set(false)
            } else {
                // typed.yml excludes generated code by rule instead: the types need its sources.
                exclude("**/generated/**")
            }
        }
        target.tasks.register("typedLint") {
            group = "verification"
            description = "Runs the rules that resolve types, the Compose design lints among them."
            dependsOn(TYPED_TASKS)
        }

        target.tasks.register("kotlinLint") {
            group = "verification"
            description = "Runs detekt and ktlint on this module."
            dependsOn("detekt", "ktlintCheck")
        }
    }
}
