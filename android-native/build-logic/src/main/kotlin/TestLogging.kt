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
