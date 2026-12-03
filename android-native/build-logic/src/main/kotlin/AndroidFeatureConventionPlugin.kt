import com.android.build.api.dsl.LibraryExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure

/**
 * A feature module under `:features:<name>`. The namespace is
 * `com.gatuno.features.<name>` with hyphens removed, because a hyphen is not
 * valid in a Java package (`app-lock` becomes `applock`).
 */
class AndroidFeatureConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("gatuno.android.library")
        target.extensions.configure<LibraryExtension> {
            namespace = "com.gatuno.features.${target.name.replace("-", "")}"
        }
    }
}
