dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal() // ktlint-gradle is published only here
    }
    versionCatalogs {
        create("libs") { from(files("../gradle/libs.versions.toml")) }
    }
}

rootProject.name = "build-logic"
