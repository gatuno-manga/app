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
// needs just `testImplementation(project(":testing"))`. It must not depend on :feature-api.
dependencies {
    api(platform(libs.compose.bom))
    api(libs.androidx.navigation.compose)
    api(libs.compose.ui.test.junit4)
    api(libs.compose.ui.test.manifest)
    api(libs.androidx.test.ext.junit)
    api(libs.junit4)
    api(libs.robolectric)
}
