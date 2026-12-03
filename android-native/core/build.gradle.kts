plugins {
    id("gatuno.rust.core")
}

android {
    namespace = "com.gatuno.core"
}

dependencies {
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}
