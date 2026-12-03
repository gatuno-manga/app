import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import javax.inject.Inject

/** ABIs the Rust core ships for: devices (arm64-v8a) and the emulator and CI (x86_64). */
internal val RUST_ABIS = listOf("arm64-v8a", "x86_64")

/** Builds the `gatuno-ffi` cdylib for every Android ABI with cargo-ndk into a jniLibs directory. */
abstract class CargoNdkBuildTask
    @Inject
    constructor(
        private val exec: ExecOperations,
    ) : DefaultTask() {
        /** Rust sources, manifests and the toolchain pin: any change rebuilds. */
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val rustSources: ConfigurableFileCollection

        /** The Cargo workspace root, the parent of `android-native/`. */
        @get:Internal
        abstract val workspaceDir: DirectoryProperty

        /** Extra cargo arguments: `--release`, `--features gatuno-ffi/test-probes`. */
        @get:Input
        abstract val cargoArgs: ListProperty<String>

        /** Android platform level passed to cargo-ndk (`-P`). */
        @get:Input
        abstract val platform: Property<Int>

        /** The NDK from `ANDROID_NDK_HOME`; the Nix store is read-only so AGP cannot fetch one. */
        @get:Internal
        abstract val ndkHome: Property<String>

        @get:OutputDirectory
        abstract val jniLibsDir: DirectoryProperty

        @TaskAction
        fun build() {
            val ndk =
                ndkHome.orNull
                    ?: throw GradleException(
                        "ANDROID_NDK_HOME is not set. Run inside `nix develop` (see CONTRIBUTING.md).",
                    )
            val abis = RUST_ABIS.flatMap { listOf("-t", it) }
            exec.exec {
                workingDir = workspaceDir.get().asFile
                environment("ANDROID_NDK_HOME", ndk)
                commandLine(
                    listOf("cargo", "ndk", "-P", platform.get().toString()) + abis +
                        listOf("-o", jniLibsDir.get().asFile.absolutePath, "build", "--locked", "-p", "gatuno-ffi") +
                        cargoArgs.get(),
                )
            }
        }
    }

/** Generates the Kotlin UniFFI bindings from a built library, so they always match its `.so`. */
abstract class GenerateUniffiKotlinTask
    @Inject
    constructor(
        private val exec: ExecOperations,
    ) : DefaultTask() {
        /** An unstripped build of the library; its metadata is what bindgen reads. */
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val library: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val config: RegularFileProperty

        /** A symbol that must not appear in the bindings (the release build must not export the probe). */
        @get:Input
        abstract val forbidden: ListProperty<String>

        @get:Internal
        abstract val workspaceDir: DirectoryProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        @TaskAction
        fun generate() {
            val out = outputDir.get().asFile
            out.deleteRecursively()
            exec.exec {
                workingDir = workspaceDir.get().asFile
                commandLine(
                    "cargo", "run", "--locked", "-q", "-p", "uniffi-bindgen", "--",
                    "generate", "--library", library.get().asFile.absolutePath,
                    "--language", "kotlin", "--no-format", "--config", config.get().asFile.absolutePath,
                    "--out-dir", out.absolutePath,
                )
            }
            val generated = out.walkTopDown().filter { it.extension == "kt" }.joinToString("\n") { it.readText() }
            forbidden.get().firstOrNull { generated.contains(it) }?.let {
                throw GradleException("Generated bindings contain `$it`, which this variant must not export.")
            }
        }
    }
