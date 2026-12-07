plugins {
    id("gatuno.rust.core")
}

android {
    namespace = "com.gatuno.core"
}

dependencies {
    testImplementation(libs.junit4)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
