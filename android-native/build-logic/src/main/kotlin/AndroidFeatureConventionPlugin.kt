import com.android.build.api.dsl.LibraryExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.tasks.testing.Test
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.withType

/**
 * A feature module under `:features:<name>`. The namespace is
 * `com.gatuno.features.<name>` with hyphens removed, because a hyphen is not
 * valid in a Java package (`app-lock` becomes `applock`).
 *
 * The plugin owns all the wiring a feature needs (Compose, navigation, the
 * `:feature-api` contract and the shared contract test), so a feature's own
 * build file is one line and adding a feature edits no shared file.
 */
class AndroidFeatureConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("gatuno.android.library")
        target.pluginManager.apply("org.jetbrains.kotlin.plugin.compose")
        target.extensions.configure<LibraryExtension> {
            namespace = "com.gatuno.features.${target.name.replace("-", "")}"
            buildFeatures.compose = true
            testOptions.unitTests.isIncludeAndroidResources = true
            // The shared contract test lives in :feature-api and runs in every feature.
            sourceSets.getByName("test").kotlin.directories
                .add(target.rootProject.file("feature-api/src/contractTest/kotlin").path)
            sourceSets.getByName("test").resources.directories
                .add(target.rootProject.file("feature-api/src/contractTest/resources").path)
        }
        target.addDependencies()
        target.tasks.withType<Test>().configureEach {
            systemProperty("gatuno.feature.id", target.name)
        }
    }

    private fun Project.addDependencies() {
        dependencies {
            add("implementation", project(":feature-api"))
            add("implementation", platform(versionCatalog("compose-bom")))
            add("implementation", versionCatalog("compose-ui"))
            add("implementation", versionCatalog("compose-material3"))
            add("implementation", versionCatalog("androidx-navigation-compose"))
            add("testImplementation", project(":testing"))
            add("testImplementation", versionCatalog("junit4"))
            add("testImplementation", versionCatalog("robolectric"))
            add("testImplementation", platform(versionCatalog("compose-bom")))
            add("testImplementation", versionCatalog("compose-ui-test-junit4"))
            add("testImplementation", versionCatalog("compose-ui-test-manifest"))
        }
    }
}
