plugins { id("com.android.application") }

// La clé de signature ne s'écrit jamais dans le projet : elle vient de l'environnement.
val cle: String? = System.getenv("RYFLOW_ANDROID_KEYSTORE")

android {
    namespace = "app.ryflow.hote"
    compileSdk = 37
    defaultConfig {
        applicationId = "{{id}}"
        minSdk = 26
        targetSdk = 37
        versionCode = {{numero}}
        versionName = "{{version}}"
    }
    signingConfigs {
        if (cle != null) create("publication") {
            storeFile = file(cle)
            storePassword = System.getenv("RYFLOW_ANDROID_PASSWORD")
            keyAlias = System.getenv("RYFLOW_ANDROID_ALIAS") ?: "ryflow"
            keyPassword = System.getenv("RYFLOW_ANDROID_KEY_PASSWORD") ?: System.getenv("RYFLOW_ANDROID_PASSWORD")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "garder.pro")
            signingConfig = signingConfigs.findByName("publication")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // Un dossier dont le nom commence par `_` est à l'application, lui aussi.
    androidResources { ignoreAssetsPattern = "!.svn:!.git:!.DS_Store:!*~" }
    lint {
        abortOnError = true
        disable += listOf("GradleDependency", "AndroidGradlePluginVersion", "OldTargetApi", "SetJavaScriptEnabled", "IconLauncherShape", "MonochromeLauncherIcon")
    }
}
