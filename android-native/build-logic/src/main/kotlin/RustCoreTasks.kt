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
import org.gradle.api.tasks.Optional
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import java.security.MessageDigest
import javax.inject.Inject

/** ABIs of the debug build: devices (arm64-v8a) and the emulator and CI (x86_64). */
internal val RUST_ABIS = listOf("arm64-v8a", "x86_64")

/** ABIs of the release build: devices only. The emulator runs the debug build (#665). */
internal val RUST_RELEASE_ABIS = listOf("arm64-v8a")

/**
 * The cargo command of every variant, after `cargo ndk`. `rustc --crate-type cdylib` and not `build`:
 * the manifest of `gatuno-ffi` also declares an rlib, for its integration tests, and cargo skips the
 * LTO of `[profile.release]`, with no warning, for a unit that builds one. `just rust-profile-guard`
 * reads this line, so keep the list on one line.
 */
internal val RUST_CARGO_ARGS = listOf("rustc", "--locked", "-p", "gatuno-ffi", "--crate-type", "cdylib")

/** Builds the `gatuno-ffi` cdylib for every Android ABI with cargo-ndk into a jniLibs directory. */
abstract class CargoNdkBuildTask
    @Inject
    constructor(
        private val exec: ExecOperations,
    ) : DefaultTask() {
        /** Rust sources, manifests, the toolchain pin and `.cargo/config.toml` (SQLite flags): any change rebuilds. */
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val rustSources: ConfigurableFileCollection

        /** The Cargo workspace root, the parent of `android-native/`. */
        @get:Internal
        abstract val workspaceDir: DirectoryProperty

        /** Extra cargo arguments: `--release`, `--features gatuno-ffi/test-probes`. */
        @get:Input
        abstract val cargoArgs: ListProperty<String>

        /** The ABIs to build (`-t`), one cargo-ndk target each. */
        @get:Input
        abstract val abis: ListProperty<String>

        /** Android platform level passed to cargo-ndk (`-P`). */
        @get:Input
        abstract val platform: Property<Int>

        /** The NDK from `ANDROID_NDK_HOME`; the Nix store is read-only so AGP cannot fetch one. */
        @get:Input
        @get:Optional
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
            val targets = abis.get().flatMap { listOf("-t", it) }
            exec.exec {
                workingDir = workspaceDir.get().asFile
                environment("ANDROID_NDK_HOME", ndk)
                commandLine(
                    listOf("cargo", "ndk", "-P", platform.get().toString()) + targets +
                        listOf("-o", jniLibsDir.get().asFile.absolutePath) + RUST_CARGO_ARGS + cargoArgs.get(),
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

        /** Symbols that must not appear in the bindings (the release build must not export the probe). */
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

/** Checks the verifier AAR against `<version> <sha256>` in a pinned file, so a rewritten upstream branch cannot swap it. */
abstract class VerifyChecksumTask : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val artifact: ConfigurableFileCollection

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val pinned: RegularFileProperty

    @get:Input
    abstract val expectedVersion: Property<String>

    @TaskAction
    fun verify() {
        val pin = pinned.get().asFile.readText().trim().split(Regex("\\s+"))
        val file = artifact.singleFile
        val actual = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
        if (pin.size != 2 || pin[0] != expectedVersion.get() || pin[1] != actual) {
            throw GradleException(
                "${file.name} is ${expectedVersion.get()} $actual but ${pinned.get().asFile.name} pins " +
                    "${pin.joinToString(" ")}. After a verifier bump, review the AAR and re-pin.",
            )
        }
    }
}
