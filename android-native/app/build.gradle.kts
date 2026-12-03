plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.gatuno.app"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "com.gatuno.app"
        // Installs beside the Flutter build (com.gatuno.app, com.gatuno.app.debug)
        // until the cutover PR drops the suffix (#331 decision 11).
        applicationIdSuffix = ".next"
        minSdk = 34
        targetSdk = 36
        versionCode = 1
        versionName = "1.0.0-dev"
    }

    buildFeatures {
        compose = true
    }
}

dependencies {
    // Temporary explicit list: #348 replaces it with discovery.
    implementation(project(":core"))
    implementation(project(":features:app-lock"))
    implementation(project(":features:authentication"))
    implementation(project(":features:book-requests"))
    implementation(project(":features:books"))
    implementation(project(":features:certificates"))
    implementation(project(":features:downloads"))
    implementation(project(":features:home"))
    implementation(project(":features:library"))
    implementation(project(":features:reading"))
    implementation(project(":features:settings"))
    implementation(project(":features:sync"))
    implementation(project(":features:users"))
    implementation(project(":features:welcome"))

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.core.ktx)
}
