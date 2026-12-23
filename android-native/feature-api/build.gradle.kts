plugins {
    id("gatuno.android.library")
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "com.gatuno.featureapi"

    defaultConfig {
        consumerProguardFiles("consumer-rules.pro")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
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
    api(project(":core"))
    api(libs.kotlinx.serialization.json)
    // `ScreenViewModel` and `screenViewModel` are the API a screen builds its ViewModel with (#587).
    api(libs.androidx.lifecycle.viewmodel.compose)

    testImplementation(project(":testing"))
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
