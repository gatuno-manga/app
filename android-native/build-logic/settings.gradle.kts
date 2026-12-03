dependencyResolutionManagement {
    repositories {
        google()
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
