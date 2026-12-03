plugins {
    `kotlin-dsl`
}

dependencies {
    compileOnly(libs.android.gradle.plugin)
    implementation(libs.detekt.gradle.plugin)
    implementation(libs.ktlint.gradle.plugin)
}

gradlePlugin {
    plugins {
        register("androidApplication") {
            id = "gatuno.android.application"
            implementationClass = "AndroidApplicationConventionPlugin"
        }
        register("androidLibrary") {
            id = "gatuno.android.library"
            implementationClass = "AndroidLibraryConventionPlugin"
        }
        register("kotlinLint") {
            id = "gatuno.kotlin.lint"
            implementationClass = "KotlinLintConventionPlugin"
        }
        register("rustCore") {
            id = "gatuno.rust.core"
            implementationClass = "RustCoreConventionPlugin"
        }
        register("androidFeature") {
            id = "gatuno.android.feature"
            implementationClass = "AndroidFeatureConventionPlugin"
        }
    }
}
