plugins {
    id("gatuno.android.library")
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.gatuno.testing"

    buildFeatures {
        compose = true
    }
}

// Test-only helpers shared by every module's unit tests. Everything is `api` so a module
// needs just `testImplementation(project(":testing"))`. It ships the shared robolectric.properties (SDK 34)
// and must not depend on :feature-api or :design-system. Consume it as testImplementation only, never from :app.
dependencies {
    // The fakes subclass the generated bindings of :core, which are part of their API.
    api(project(":core"))
    api(platform(libs.compose.bom))
    api(libs.androidx.navigation.compose)
    api(libs.compose.ui.test.junit4)
    api(libs.compose.ui.test.manifest)
    api(libs.androidx.test.ext.junit)
    api(libs.junit4)
    api(libs.robolectric)
}
