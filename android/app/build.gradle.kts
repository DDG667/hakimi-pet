import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val localKeystoreProps = Properties().apply {
    val file = rootProject.file("keystore.properties")
    if (file.exists()) {
        file.inputStream().use { load(it) }
    }
}

fun signingProp(envKey: String, propKey: String): String? =
    System.getenv(envKey)?.takeIf { it.isNotBlank() }
        ?: localKeystoreProps.getProperty(propKey)?.takeIf { it.isNotBlank() }

val keystorePath = signingProp("ANDROID_KEYSTORE_PATH", "storeFile")
val keystorePassword = signingProp("KEYSTORE_PASSWORD", "storePassword")
val signingKeyAlias = signingProp("KEY_ALIAS", "keyAlias")
val signingKeyPassword = signingProp("KEY_PASSWORD", "keyPassword")
val hasReleaseSigning = keystorePath != null &&
    keystorePassword != null &&
    signingKeyAlias != null &&
    signingKeyPassword != null &&
    file(keystorePath).exists()

val enableSelfUpdate = !project.hasProperty("disableSelfUpdate")

android {
    namespace = "dev.cplus.hakimi.pet"
    compileSdk = 36

    defaultConfig {
        applicationId = "dev.cplus.hakimi.pet"
        minSdk = 26
        targetSdk = 35
        versionCode = 62
        versionName = "0.6.2"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }

        buildConfigField("boolean", "ENABLE_SELF_UPDATE", enableSelfUpdate.toString())
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(keystorePath!!)
                storePassword = keystorePassword
                keyAlias = signingKeyAlias
                keyPassword = signingKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
        debug {
            isMinifyEnabled = false
        }
    }

    if (!enableSelfUpdate) {
        sourceSets {
            getByName("debug") {
                manifest.srcFile("src/noSelfUpdate/AndroidManifest.xml")
            }
            getByName("release") {
                manifest.srcFile("src/noSelfUpdate/AndroidManifest.xml")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.04.01")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
}
