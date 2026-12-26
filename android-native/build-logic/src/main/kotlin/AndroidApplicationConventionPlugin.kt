import com.android.build.api.dsl.ApplicationExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure

/** Shared SDK levels for the application module (ADR 0001). */
class AndroidApplicationConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("com.android.application")
        target.pluginManager.apply("gatuno.kotlin.lint")
        target.logFailedTests()
        target.limitDexMerges()
        target.registerReleaseDependencies()
        target.extensions.configure<ApplicationExtension> {
            compileSdk = COMPILE_SDK
            buildToolsVersion = BUILD_TOOLS
            defaultConfig.minSdk = MIN_SDK
            defaultConfig.targetSdk = TARGET_SDK
        }
    }
}
