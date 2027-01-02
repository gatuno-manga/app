pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        // CI sets GATUNO_MAVEN_MIRROR: the app's dependencies (the unit-test runtime classpath
        // among them) are tried on this mirror before Maven Central, which rate-limits shared
        // runners (#670, #721). Plugins and build-logic stay on Central (see pluginManagement).
        // Gradle falls through to the next repository only on a 404, so a mirror outage fails
        // resolution: the mirror is a hard dependency of CI. Its .sha1/.sha256 files come from the
        // same origin, so they catch corruption only; gradle/verification-metadata.xml (checksums
        // taken from Central) is what catches a stale or compromised mirror. Unset locally.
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

// The Compose design lint rules of jaoppb/tools (#939), built from the tag the version catalog names.
sourceControl {
    gitRepository(java.net.URI("https://github.com/jaoppb/tools.git")) {
        producesModule("io.github.jaoppb:design-lints-compose")
        rootDir = "packages/design-lints-compose"
    }
}

// Custom detekt rules, consumed as `com.gatuno:detekt-rules` by gatuno.kotlin.lint.
includeBuild("detekt-rules")

rootProject.name = "gatuno-native"

include(":app", ":core", ":device-tests", ":design-system", ":feature-api", ":testing")

// Every directory under features/ with a build file is a feature module, so a new
// feature adds its own directory and edits no shared file (#331 decision 2).
file("features")
    .listFiles { dir -> dir.isDirectory && File(dir, "build.gradle.kts").exists() }
    .orEmpty()
    .sortedBy { it.name }
    .forEach { include(":features:${it.name}") }
