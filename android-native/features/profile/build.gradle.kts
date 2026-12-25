plugins {
    id("gatuno.android.feature")
}

android {
    // The reduction of real photos needs the image codecs of a device (`ImageReductionInstrumentedTest`).
    defaultConfig.testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
}

dependencies {
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
