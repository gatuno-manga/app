dependencyResolutionManagement {
    repositories {
        // CI only: see settings.gradle.kts (#670, #721).
        providers.environmentVariable("GATUNO_MAVEN_MIRROR").orNull?.takeIf { it.isNotBlank() }?.let { url ->
            maven(url) { name = "MavenCentralMirror" }
        }
        mavenCentral()
    }
    versionCatalogs {
        create("libs") { from(files("../gradle/libs.versions.toml")) }
    }
}

rootProject.name = "detekt-rules"
