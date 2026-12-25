plugins {
    id("gatuno.android.application")
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.gatuno.app"

    defaultConfig {
        applicationId = "com.gatuno.app"
        // Installs beside the Flutter build (com.gatuno.app, com.gatuno.app.debug)
        // until the cutover PR drops the suffix (#331 decision 11).
        applicationIdSuffix = ".next"
        versionCode = 1
        versionName = "1.0.0-dev"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildFeatures {
        compose = true
    }

    // The Compose and provider tests read the app's own resources and manifest.
    testOptions.unitTests.isIncludeAndroidResources = true
}

dependencies {
    implementation(project(":core"))
    implementation(project(":design-system"))
    implementation(project(":feature-api"))
    // Every feature module is a dependency; its entry is found by ServiceLoader at runtime.
    rootProject
        .project(":features")
        .childProjects.values
        .forEach { implementation(it) }
    implementation(libs.androidx.navigation.compose)

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.core.ktx)
    // The Worker base of the init contract (#564); the foreground service base waits on the main dispatcher.
    implementation(libs.androidx.work.runtime)
    implementation(libs.kotlinx.coroutines.android)

    testImplementation(project(":testing"))
    testImplementation(libs.junit4)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.androidx.work.testing)
    androidTestImplementation(libs.androidx.work.testing)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}

// `:device-tests` runs against the installed app, and the instrumented tests of this module
// uninstall it when they end.
tasks.matching { it.name == "installDebug" }.configureEach { mustRunAfter("connectedDebugAndroidTest") }
