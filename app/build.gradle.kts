plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

import java.util.Base64
import java.util.Properties
import java.io.FileInputStream

val keystoreProps = Properties().apply {
    val f = rootProject.file("keystore.properties")
    if (f.exists()) FileInputStream(f).use { load(it) }
}
// Environment first (CI), then the local properties file.
val envKsPass: String? = System.getenv("KEYSTORE_PASSWORD")
val envKsB64: String? = System.getenv("KEYSTORE_B64")
val ksFile: java.io.File? = when {
    envKsB64 != null -> {
        val f = layout.buildDirectory.file("signing/curvelab-release.jks").get().asFile
        f.parentFile.mkdirs()
        f.writeBytes(Base64.getMimeDecoder().decode(envKsB64))
        f
    }
    keystoreProps.isNotEmpty() -> rootProject.file(keystoreProps.getProperty("storeFile"))
    else -> null
}

android {
    namespace = "dev.simomistralii.curvelab"
    compileSdk = 34

    defaultConfig {
        applicationId = "dev.simomistralii.curvelab"
        minSdk = 26
        targetSdk = 34
        versionCode = 5
        versionName = "0.5.0"
        // 0.2.0 shipped arm64 only, so it would not install on a 32-bit phone and
        // would not run in an emulator. build-native.sh builds all three.
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }
    signingConfigs {
        if (ksFile != null) {
            create("release") {
                storeFile = ksFile
                storePassword = envKsPass ?: keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias", "curvelab")
                keyPassword = envKsPass ?: keystoreProps.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            if (ksFile != null) signingConfig = signingConfigs.getByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures {
        compose = true
        // The network User-Agent names the real version instead of a string that
        // went stale the first time the version changed.
        buildConfig = true
    }
    // Uncompressed and page-aligned in the APK, which is what lets a 16 KB-page
    // device map the library instead of refusing to load it.
    packaging { jniLibs { useLegacyPackaging = false } }
    packaging { resources { excludes += "/META-INF/{AL2.0,LGPL2.1}" } }
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all { it.maxHeapSize = "900m" }
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.work:work-runtime-ktx:2.9.1")
    // CameraX plus ZXing core: an embedded decoder, no Google Play Services.
    implementation("androidx.camera:camera-core:1.3.4")
    implementation("androidx.camera:camera-camera2:1.3.4")
    implementation("androidx.camera:camera-lifecycle:1.3.4")
    implementation("androidx.camera:camera-view:1.3.4")
    implementation("com.google.zxing:core:3.5.3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("androidx.test:core:1.6.1")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
