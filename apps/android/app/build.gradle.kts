plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose)
    alias(libs.plugins.serialization)
    alias(libs.plugins.ktfmt)
}

android {
    namespace = "app.canapp"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "io.github.timothefcn.canapp"
        // Android TV 8, and the variable font.
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        debug { applicationIdSuffix = ".debug" }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }

    buildFeatures { buildConfig = true }
    // Each profile has its own language, whatever that of the device.
    bundle { language { enableSplit = false } }
    androidResources { localeFilters += listOf("en", "fr") }
    lint {
        warningsAsErrors = true
        // Newer versions are no reason for a check to start failing.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

kotlin { jvmToolchain(21) }

composeCompiler { stabilityConfigurationFiles.add(layout.projectDirectory.file("stability.conf")) }

ktfmt {
    kotlinLangStyle()
    maxWidth = 120
}

// Written by packages/api.
tasks.withType<com.ncorti.ktfmt.gradle.tasks.KtfmtBaseTask>().configureEach { exclude("**/api/Api.kt") }

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.activity.compose)
    implementation(libs.coil.compose)
    implementation(libs.coil.okhttp)
    implementation(libs.compose.foundation)
    implementation(libs.coroutines.android)
    implementation(libs.lifecycle.compose)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.hls)
    implementation(libs.media3.okhttp)
    implementation(libs.navigation3.ui)
    implementation(libs.okhttp)
    implementation(libs.serialization.json)

    testImplementation(libs.coroutines.test)
    testImplementation(libs.junit)
    testImplementation(libs.okhttp.mockwebserver)
}
