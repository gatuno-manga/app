package com.gatuno.core.start

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * A callback passed in the config record never calls the `Core` accessor (#564): Rust calls it
 * while `Core` is still being built, so the call would wait for itself.
 *
 * The check is on names, as the detekt rules are: it finds every Kotlin class or object under
 * `android-native/` that implements an interface of the record, and fails when a file of its
 * package names the accessor. So the `BiometricPrompt` shell of #430 is covered when it lands.
 */
class ConfigCallbacksTest {
    private fun androidNative(): File =
        generateSequence(File("").absoluteFile) { it.parentFile }
            .first { File(it, "settings.gradle.kts").isFile }

    private fun mainSources(): List<File> =
        androidNative()
            .walkTopDown()
            .onEnter { it.name != "build" && it.name != ".gradle" && it.name != "detekt-rules" }
            .filter { it.isFile && it.extension == "kt" && it.path.contains("/src/main/kotlin/") }
            .toList()

    private fun implementations(): List<File> = mainSources().filter { IMPLEMENTS.containsMatchIn(it.readText()) }

    @Test
    fun theImplementationsOfTheRecordsCallbacksAreFound() {
        assertEquals(
            listOf("KeystoreSecretStore.kt", "NoUiBiometricPrompt.kt"),
            implementations().map { it.name }.sorted(),
        )
    }

    @Test
    fun noFileOfAPackageThatImplementsACallbackNamesTheAccessor() {
        val packages = implementations().map { it.parentFile }.distinct()
        val files =
            packages.flatMap { directory ->
                directory.listFiles { file -> file.extension == "kt" }.orEmpty().toList()
            }
        assertTrue("no file to check: the walk is broken", files.size >= 2)
        val offenders = files.filter { file -> ACCESSOR_NAMES.any { it in file.readText() } }
        assertEquals("a callback of the config record names the Core accessor", emptyList<File>(), offenders)
    }

    @Test
    fun theCheckFindsANamedAndAnAnonymousImplementationThatNamesTheAccessor() {
        val offenders =
            listOf(
                "internal class Prompt(context: Context) : Activity(), BiometricPrompt {\n" +
                    "    suspend fun core() = awaitCore(context)\n}",
                "val prompt = object : BiometricPrompt {\n" +
                    "    override suspend fun prompt(f: CredentialFallback) = awaitCore(context)\n}",
                "val store = object : Closeable, SecretStore {\n    fun again() = retryCoreInit(context)\n}",
                "object Store : SecretStore {\n    val start = com.gatuno.core.start.CoreInit::class\n}",
            )
        for (offender in offenders) {
            assertTrue(offender, IMPLEMENTS.containsMatchIn(offender))
            assertTrue(offender, ACCESSOR_NAMES.any { it in offender })
        }
    }

    @Test
    fun theCheckDoesNotTakeAUseOfAnInterfaceForAnImplementation() {
        val uses =
            listOf(
                "class Holder(private val store: SecretStore) {\n}",
                "val failure = SecretStoreFailure.Transient()",
                "import com.gatuno.core.ffi.BiometricPrompt",
            )
        for (use in uses) assertTrue(use, !IMPLEMENTS.containsMatchIn(use))
    }

    private companion object {
        /**
         * The supertype list of a class (after its constructor) or of an object, named or
         * anonymous (`object : BiometricPrompt`), that names an interface of the record. A
         * function that returns one matches too; the test that pins the list of files shows it.
         */
        val IMPLEMENTS =
            Regex(
                """(?:\)|\b(?:class|object)(?:\s+\w+)?)\s*:\s*[^{}=]*?""" +
                    """\b(?:SecretStore|BiometricPrompt)\b(?!\w)(?!\s*\.)""",
            )

        /** How code reaches the accessor: its two functions, or anything else of their package. */
        val ACCESSOR_NAMES = listOf("awaitCore", "retryCoreInit", "com.gatuno.core.start")
    }
}
