import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

// Firebase needs app/google-services.json, which is per-project and gitignored.
// Without it the build still succeeds and FCM registration is skipped at runtime.
if (file("google-services.json").exists()) {
    apply(
        plugin =
            libs.plugins.google.services
                .get()
                .pluginId,
    )
}

// Play upload key for release builds: android/keystore.properties (gitignored) or the
// OSCAR_UPLOAD_* env vars. Without a store file the release build stays unsigned.
val keystoreProperties =
    Properties().apply {
        val file = rootProject.file("keystore.properties")
        if (file.exists()) file.inputStream().use { load(it) }
    }

fun signingValue(
    key: String,
    env: String,
): String? = keystoreProperties.getProperty(key) ?: System.getenv(env)

val uploadStoreFile = signingValue("storeFile", "OSCAR_UPLOAD_STORE_FILE")

// Server prefilled in the login of release builds. The app talks to several servers, so this is
// only a convenience: set `oscar.apiBaseUrl` in ~/.gradle/gradle.properties (or pass
// -Poscar.apiBaseUrl=...) or the OSCAR_API_BASE_URL env var to your own backend.
val releaseApiBaseUrl: String =
    (findProperty("oscar.apiBaseUrl") as String?)
        ?: System.getenv("OSCAR_API_BASE_URL")
        ?: "https://api.oscar.example.com"

android {
    namespace = "lu.osc.oscar"
    compileSdk = 36

    defaultConfig {
        // Shared with the iOS bundle ID. Changing it means a new Play listing,
        // not an update for existing users.
        applicationId = "lu.osc.oscar"
        minSdk = 26
        targetSdk = 36
        // Play rejects an upload whose versionCode isn't higher than every earlier one;
        // pass a higher one with -PoscarVersionCode. Bump versionName
        // here for a new version.
        versionCode = (findProperty("oscarVersionCode") as String?)?.toInt() ?: 2
        versionName = "1.0.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        if (uploadStoreFile != null) {
            create("upload") {
                storeFile = rootProject.file(uploadStoreFile)
                storePassword = signingValue("storePassword", "OSCAR_UPLOAD_STORE_PASSWORD")
                keyAlias = signingValue("keyAlias", "OSCAR_UPLOAD_KEY_ALIAS")
                keyPassword = signingValue("keyPassword", "OSCAR_UPLOAD_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        debug {
            // Local backend in dev, production otherwise (same split as ios/AppConfig.swift).
            // 10.0.2.2 is the emulator's alias for the host's loopback.
            buildConfigField("String", "API_BASE_URL", "\"http://10.0.2.2:8080\"")
        }
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            buildConfigField("String", "API_BASE_URL", "\"$releaseApiBaseUrl\"")
            if (uploadStoreFile != null) signingConfig = signingConfigs.getByName("upload")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.core.splashscreen)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.navigation.compose)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.extended)
    debugImplementation(libs.androidx.compose.ui.tooling)

    implementation(libs.okhttp)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)

    implementation(libs.osmdroid.android)

    implementation(platform(libs.firebase.bom))
    implementation(libs.firebase.messaging)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
}
