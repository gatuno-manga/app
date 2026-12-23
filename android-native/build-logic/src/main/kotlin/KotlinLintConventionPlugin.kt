import io.gitlab.arturbosch.detekt.Detekt
import io.gitlab.arturbosch.detekt.extensions.DetektExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.register
import org.gradle.kotlin.dsl.withType
import org.jlleitschuh.gradle.ktlint.KtlintExtension

/**
 * detekt and ktlint with the cosmo limits (#331 decision 5) for a module.
 * Configuration is shared: `config/detekt/detekt.yml` and `.editorconfig`.
 * `kotlinLint` runs both; `ktlintFormat` fixes formatting.
 */
class KotlinLintConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("io.gitlab.arturbosch.detekt")
        target.pluginManager.apply("org.jlleitschuh.gradle.ktlint")

        target.extensions.configure<DetektExtension> {
            buildUponDefaultConfig = true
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
        }
        // detekt's default jvmTarget is lower than the Java level the code compiles to.
        target.tasks.withType<Detekt>().configureEach {
            jvmTarget = "17"
            exclude("**/generated/**")
        }

        target.tasks.register("kotlinLint") {
            group = "verification"
            description = "Runs detekt and ktlint on this module."
            dependsOn("detekt", "ktlintCheck")
        }
    }
}
