dependencyResolutionManagement {
    repositories {
        google()
        // CI only: see settings.gradle.kts (#670, #721).
        providers.environmentVariable("GATUNO_MAVEN_MIRROR").orNull?.takeIf { it.isNotBlank() }?.let { url ->
            maven(url) { name = "MavenCentralMirror" }
        }
        mavenCentral()
        // ktlint-gradle is published only here; nothing else may come from the portal.
        exclusiveContent {
            forRepository { gradlePluginPortal() }
            filter { includeGroup("org.jlleitschuh.gradle") }
        }
    }
    versionCatalogs {
        create("libs") { from(files("../gradle/libs.versions.toml")) }
    }
}

rootProject.name = "build-logic"
