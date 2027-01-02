import com.android.build.api.dsl.LibraryExtension
import com.android.build.api.variant.LibraryAndroidComponentsExtension
import org.gradle.api.GradleException
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.register
import java.io.File

/** Probes the release bindings must not have. */
private val PROBES = listOf("probePanic", "probeScreen", "probeDownloadBook", "probeSignIn", "probeAllowMobileData", "probeTurnLockOn")

private const val VERIFIER_GROUP_MODULE = "org.rustls:rustls-platform-verifier"

/**
 * Builds the Rust core (`crates/ffi`) for Android with cargo-ndk, generates its Kotlin
 * bindings and wires both into every variant of the module, so `assemble*` needs nothing
 * checked in. Debug builds enable the `test-probes` feature (a panicking call and the probe
 * screen object for the instrumented tests); release builds never do.
 *
 * Also pulls the Android half of rustls-platform-verifier at the version of the matching
 * crate in Cargo.lock (a mismatch breaks the JNI lookups at runtime) and fails the build
 * when its AAR does not match the checksum pinned in `gradle/rustls-platform-verifier.sha256`.
 */
class RustCoreConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        target.pluginManager.apply("gatuno.android.library")
        val workspace = target.rootDir.parentFile
        val coreVersion = cargoVersion(workspace.resolve("Cargo.toml"), "[workspace.package]")
        val verifierVersion = cargoVersion(workspace.resolve("Cargo.lock"), "name = \"rustls-platform-verifier-android\"")

        target.extensions.configure<LibraryExtension> {
            defaultConfig.ndk.abiFilters += RUST_ABIS
            defaultConfig.testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
            defaultConfig.consumerProguardFiles("consumer-rules.pro")
            defaultConfig.buildConfigField("String", "RUST_CORE_VERSION", "\"$coreVersion\"")
            buildFeatures.buildConfig = true
        }
        target.extensions.getByType<LibraryAndroidComponentsExtension>().onVariants { variant ->
            val (build, generate) = registerForVariant(target, variant.name, variant.buildType == "debug")
            variant.sources.jniLibs?.addGeneratedSourceDirectory(build, CargoNdkBuildTask::jniLibsDir)
            variant.sources.kotlin?.addGeneratedSourceDirectory(generate, GenerateUniffiKotlinTask::outputDir)
        }
        val verifier = "$VERIFIER_GROUP_MODULE:$verifierVersion"
        target.dependencies {
            add("implementation", verifier)
            // `api`: the flows of `com.gatuno.core.stream` put `Flow` in the API of the module (#381).
            add("api", "${target.versionCatalog("kotlinx-coroutines-android").get().module}:${target.versionString("kotlinx-coroutines")}")
            add("implementation", "${target.versionCatalog("jna").get().module}:${target.versionString("jna")}@aar")
        }
        registerChecksumCheck(target, verifier, verifierVersion)
    }

    private fun registerChecksumCheck(
        project: Project,
        notation: String,
        version: String,
    ) {
        val aar = project.configurations.detachedConfiguration(project.dependencies.create("$notation@aar"))
        aar.isTransitive = false
        val check =
            project.tasks.register<VerifyChecksumTask>("verifyRustlsPlatformVerifierChecksum") {
                group = "verification"
                description = "Fails when the rustls-platform-verifier AAR differs from its pinned checksum."
                artifact.from(aar)
                pinned.set(project.rootProject.file("gradle/rustls-platform-verifier.sha256"))
                expectedVersion.set(version)
            }
        project.tasks.named("preBuild") { dependsOn(check) }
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
                    workspace.resolve(".cargo/config.toml"),
                )
                abis.set(if (probes) RUST_ABIS else RUST_RELEASE_ABIS)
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
                forbidden.set(if (probes) emptyList() else PROBES)
                outputDir.set(layout.buildDirectory.dir("rust/$variant/kotlin"))
            }
        build to generate
    }
}

/** The first `version = "x"` after the line [marker] in a Cargo manifest or lockfile. */
private fun cargoVersion(
    file: File,
    marker: String,
): String {
    val lines = file.readLines()
    val start = lines.indexOfFirst { it.trim() == marker }
    if (start < 0) throw GradleException("`$marker` not found in $file")
    return lines
        .drop(start + 1)
        .firstOrNull { it.startsWith("version = ") }
        ?.substringAfter('"')
        ?.substringBefore('"')
        ?: throw GradleException("no version after `$marker` in $file")
}
