plugins {
    id("gatuno.android.library")
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.gatuno.designsystem"

    buildFeatures {
        compose = true
    }

    testOptions.unitTests.isIncludeAndroidResources = true
}

// The one home of the theme, the atoms and molecules, the image atom and the shared strings.
// It depends on :core, on :feature-api (where the shell places a page) and on no feature module.
dependencies {
    implementation(project(":core"))
    // `PanePlacement` is a parameter of the sub-page template.
    api(project(":feature-api"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    // The image atom: Coil decodes the file whose path the Rust core answers. No network
    // artifact of Coil is added, because Kotlin never opens HTTP.
    implementation(libs.coil.compose)

    testImplementation(project(":testing"))
    testImplementation(libs.kotlinx.coroutines.test)
}
