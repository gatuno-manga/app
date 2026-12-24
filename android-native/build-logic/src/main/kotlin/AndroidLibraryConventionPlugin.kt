import com.android.build.api.dsl.LibraryExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure

/** Shared SDK levels for every Android library module (ADR 0001). */
class AndroidLibraryConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("com.android.library")
        target.pluginManager.apply("gatuno.kotlin.lint")
        target.logFailedTests()
        target.useRobolectricMirror()
        target.extensions.configure<LibraryExtension> {
            compileSdk = COMPILE_SDK
            buildToolsVersion = BUILD_TOOLS
            defaultConfig.minSdk = MIN_SDK
        }
    }
}
