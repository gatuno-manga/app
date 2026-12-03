plugins {
    id("gatuno.android.library")
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.gatuno.featureapi"

    defaultConfig {
        consumerProguardFiles("consumer-rules.pro")
    }

    buildFeatures {
        compose = true
    }

    testOptions.unitTests.isIncludeAndroidResources = true
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    api(libs.androidx.navigation.compose)

    testImplementation(project(":testing"))
}
