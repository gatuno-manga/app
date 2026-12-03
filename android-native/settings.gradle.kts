// Temporary explicit module list: #346 owns the scaffold, #348 replaces it with
// discovery so a new feature no longer edits this file.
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
        mavenCentral()
    }
}

// Custom detekt rules, consumed as `com.gatuno:detekt-rules` by gatuno.kotlin.lint.
includeBuild("detekt-rules")

rootProject.name = "gatuno-native"

include(":app", ":core")

include(":features:app-lock")
include(":features:authentication")
include(":features:book-requests")
include(":features:books")
include(":features:certificates")
include(":features:downloads")
include(":features:home")
include(":features:library")
include(":features:reading")
include(":features:settings")
include(":features:sync")
include(":features:users")
include(":features:welcome")
