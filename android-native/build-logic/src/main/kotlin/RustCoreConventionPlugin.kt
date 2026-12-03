import com.android.build.api.dsl.LibraryExtension
import com.android.build.api.variant.LibraryAndroidComponentsExtension
import org.gradle.api.GradleException
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.provider.Provider
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.register

/**
 * Builds the Rust core (`crates/ffi`) for Android with cargo-ndk, generates its Kotlin
 * bindings and wires both into every variant of the module, so `assemble*` needs nothing
 * checked in. Debug builds enable the `test-probes` feature (a panicking call for the
 * instrumented test); release builds never do.
 *
 * Also pulls the Android half of rustls-platform-verifier at the version of the matching
 * crate in Cargo.lock, since a mismatch breaks the JNI lookups at runtime.
 */
class RustCoreConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("gatuno.android.library")
        target.extensions.getByType<LibraryAndroidComponentsExtension>().onVariants { variant ->
            registerForVariant(target, variant.name, variant.buildType == "debug").let { (build, generate) ->
                variant.sources.jniLibs?.addGeneratedSourceDirectory(build, CargoNdkBuildTask::jniLibsDir)
                variant.sources.kotlin?.addGeneratedSourceDirectory(generate, GenerateUniffiKotlinTask::outputDir)
            }
        }
        target.extensions.configure<LibraryExtension> {
            defaultConfig.ndk.abiFilters += RUST_ABIS
        }
        target.dependencies {
            add("implementation", verifierVersion(target).map { "org.rustls:rustls-platform-verifier:$it" })
            add("implementation", "${target.versionCatalog("jna").get().module}:${target.versionString("jna")}@aar")
        }
    }

    private fun registerForVariant(
        project: Project,
        variant: String,
        probes: Boolean,
    ) = project.run {
        val capital = variant.replaceFirstChar { it.uppercase() }
        val workspace = rootDir.parentFile
        val build =
            tasks.register<CargoNdkBuildTask>("cargoNdkBuild$capital") {
                group = "build"
                description = "Builds the Rust core for $variant with cargo-ndk."
                workspaceDir.set(workspace)
                rustSources.from(
                    fileTree(workspace.resolve("crates")) { exclude("**/target/**") },
                    workspace.resolve("Cargo.toml"),
                    workspace.resolve("Cargo.lock"),
                    workspace.resolve("rust-toolchain.toml"),
                )
                platform.set(MIN_SDK)
                ndkHome.set(providers.environmentVariable("ANDROID_NDK_HOME"))
                cargoArgs.set(if (probes) listOf("--features", "gatuno-ffi/test-probes") else listOf("--release"))
                jniLibsDir.set(layout.buildDirectory.dir("rust/$variant/jniLibs"))
            }
        val generate =
            tasks.register<GenerateUniffiKotlinTask>("generateUniffiKotlin$capital") {
                group = "build"
                description = "Generates the Kotlin UniFFI bindings for $variant."
                workspaceDir.set(workspace)
                library.set(build.flatMap { it.jniLibsDir.file("arm64-v8a/libgatuno_ffi.so") })
                config.set(workspace.resolve("crates/ffi/uniffi.toml"))
                forbidden.set(if (probes) emptyList() else listOf("probePanic"))
                outputDir.set(layout.buildDirectory.dir("rust/$variant/kotlin"))
            }
        build to generate
    }

    private fun verifierVersion(project: Project): Provider<String> =
        project.providers.provider {
            val lock = project.rootDir.parentFile.resolve("Cargo.lock").readLines()
            val name = lock.indexOfFirst { it.trim() == "name = \"rustls-platform-verifier-android\"" }
            lock
                .drop(name + 1)
                .firstOrNull { it.startsWith("version = ") }
                ?.substringAfter('"')
                ?.substringBefore('"')
                ?.takeIf { name >= 0 && it.isNotEmpty() }
                ?: throw GradleException("rustls-platform-verifier-android is not in Cargo.lock")
        }
}
