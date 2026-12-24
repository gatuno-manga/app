import org.gradle.api.Project
import org.gradle.api.tasks.testing.Test
import org.gradle.api.tasks.testing.logging.TestExceptionFormat
import org.gradle.kotlin.dsl.withType

/**
 * Makes a failed unit test name itself in the log (#721): by default Gradle prints only the task
 * line, so a flaky test that failed in CI could not be told from the log. Passing tests stay quiet.
 */
fun Project.logFailedTests() {
    tasks.withType<Test>().configureEach {
        testLogging {
            events("failed")
            exceptionFormat = TestExceptionFormat.FULL
            showStackTraces = true
            showStandardStreams = false
        }
    }
}

/**
 * Robolectric downloads android-all into ~/.m2 itself, outside Gradle. In CI the same mirror as
 * the Gradle repositories (GATUNO_MAVEN_MIRROR) serves it, with Maven Central as the fallback (#670, #721).
 */
fun Project.useRobolectricMirror() {
    val mirror = providers.environmentVariable("GATUNO_MAVEN_MIRROR").orNull?.takeIf { it.isNotBlank() } ?: return
    tasks.withType<Test>().configureEach {
        systemProperty("robolectric.dependency.repo.url", mirror)
    }
}
