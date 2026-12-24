pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        // CI sets GATUNO_MAVEN_MIRROR so Maven Central's rate limits and dropped connections
        // (#670, #721) hit a mirror first; mavenCentral() stays next as the fallback and the files
        // are the same, so nothing is trusted that was not before. Unset locally.
        providers.environmentVariable("GATUNO_MAVEN_MIRROR").orNull?.takeIf { it.isNotBlank() }?.let { url ->
            maven(url) { name = "MavenCentralMirror" }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        // CI sets GATUNO_MAVEN_MIRROR so Maven Central's rate limits and dropped connections
        // (#670, #721) hit a mirror first; mavenCentral() stays next as the fallback and the files
        // are the same, so nothing is trusted that was not before. Unset locally.
        providers.environmentVariable("GATUNO_MAVEN_MIRROR").orNull?.takeIf { it.isNotBlank() }?.let { url ->
            maven(url) { name = "MavenCentralMirror" }
        }
        mavenCentral()
        // The Android half of rustls-platform-verifier is published only here, as a
        // GitHub-hosted Maven repo; nothing else may come from it.
        exclusiveContent {
            forRepository {
                maven("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
            }
            filter { includeGroup("org.rustls") }
        }
    }
}

// Custom detekt rules, consumed as `com.gatuno:detekt-rules` by gatuno.kotlin.lint.
includeBuild("detekt-rules")

rootProject.name = "gatuno-native"

include(":app", ":core", ":design-system", ":feature-api", ":testing")

// Every directory under features/ with a build file is a feature module, so a new
// feature adds its own directory and edits no shared file (#331 decision 2).
file("features")
    .listFiles { dir -> dir.isDirectory && File(dir, "build.gradle.kts").exists() }
    .orEmpty()
    .sortedBy { it.name }
    .forEach { include(":features:${it.name}") }
