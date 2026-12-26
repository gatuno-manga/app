plugins {
    id("gatuno.rust.core")
}

android {
    namespace = "com.gatuno.core"

    // The test of the prompt texts reads the resources of this module.
    testOptions.unitTests.isIncludeAndroidResources = true
}

dependencies {
    // `FileProvider.getUriForFile`, for the log-file helper.
    implementation(libs.androidx.core.ktx)

    // `FakeCore` for the accessor tests; :testing depends on this module's main code only.
    testImplementation(project(":testing"))
    testImplementation(libs.junit4)
    testImplementation(libs.kotlinx.coroutines.test)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
