plugins {
    id("gatuno.rust.core")
}

android {
    namespace = "com.gatuno.core"

    defaultConfig {
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }

    buildFeatures {
        buildConfig = true
    }
}

// The version of the Rust core, which the instrumented test compares with Core.version().
val workspaceManifest = rootDir.parentFile.resolve("Cargo.toml").readText()
val rustCoreVersion =
    Regex("""(?m)^version = "([^"]+)"""")
        .find(workspaceManifest.substringAfter("[workspace.package]"))
        ?.groupValues
        ?.get(1)
        ?: error("version missing from [workspace.package] in Cargo.toml")

android.defaultConfig.buildConfigField("String", "RUST_CORE_VERSION", "\"$rustCoreVersion\"")

dependencies {
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
