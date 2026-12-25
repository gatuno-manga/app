// Tests that drive the installed :app from a process of their own (#762). An instrumented test of
// a library runs in the package of its own APK, so these can close, kill and clear the app, and the
// system treats the app as one that no test instruments: an instrumented app may start a
// foreground service from the background, which the system refuses to the app on its own.
plugins {
    id("gatuno.android.library")
}

android {
    namespace = "com.gatuno.devicetests"
    defaultConfig.testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
}

dependencies {
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
}

tasks.matching { it.name == "connectedDebugAndroidTest" }.configureEach {
    dependsOn(":app:installDebug")
    // They press Home and open the shade, so no test of another module may be on screen.
    val others = rootProject.subprojects.filter { it != project && it.buildFile.exists() }
    mustRunAfter(others.map { "${it.path}:connectedDebugAndroidTest" })
}
