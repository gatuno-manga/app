// Puts AGP on the root classpath so the build-logic convention plugins, which
// only compile against it, see the same classes at runtime.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
