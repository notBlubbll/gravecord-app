plugins {
    id("com.android.application") version "8.7.3"
}

android {
    namespace = "sun.bird.spacebar"
    compileSdk = 35

    defaultConfig {
        applicationId = "sun.bird.spacebar"
        minSdk = 21
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
