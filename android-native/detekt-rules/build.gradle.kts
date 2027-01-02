plugins {
    alias(libs.plugins.kotlin.jvm)
}

// Resolved by the app build as `com.gatuno:detekt-rules` through includeBuild.
group = "com.gatuno"

kotlin {
    jvmToolchain(17)
}

dependencies {
    compileOnly(libs.detekt.api)

    testImplementation(libs.detekt.api)
    testImplementation(libs.detekt.core)
    testImplementation(libs.detekt.rules)
    testImplementation(libs.detekt.tooling)
    testImplementation(libs.compose.rules.detekt)
    testImplementation(platform(libs.junit.bom))
    testImplementation(libs.junit.jupiter)
    // What the engine needs to parse a file outside the Gradle plugin: the standalone analysis API.
    testRuntimeOnly(libs.detekt.cli)
    testRuntimeOnly(libs.junit.platform.launcher)
}

tasks.test {
    useJUnitPlatform()
    // The tests lint fixtures with the very config the app build uses, so a
    // threshold edited there fails a test here.
    systemProperty("gatuno.detekt.config", rootDir.resolve("../config/detekt/detekt.yml").absolutePath)
    systemProperty("gatuno.detekt.typedConfig", rootDir.resolve("../config/detekt/typed.yml").absolutePath)
    systemProperty("gatuno.detekt.fixtures", projectDir.resolve("src/test/resources/fixtures").absolutePath)
}
