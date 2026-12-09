plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val rustProjectDir = rootProject.file("../../core-engine")
val cargoBin = "${System.getProperty("user.home")}/.cargo/bin/cargo"
val uniffiOutDir = layout.buildDirectory.dir("generated/uniffi")
val jniLibsOutDir = layout.buildDirectory.dir("rustJniLibs")

android {
    namespace = "com.example.memory"
    compileSdk {
        version = release(36) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "com.example.memory"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "1.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
    }
    sourceSets {
        getByName("main") {
            jniLibs.srcDir(jniLibsOutDir.get().asFile)
            java.srcDir(uniffiOutDir.get().asFile)
            kotlin.srcDir(uniffiOutDir.get().asFile)
        }
    }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.14.0@aar")
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    testImplementation(libs.junit)
    androidTestImplementation(platform(libs.androidx.compose.bom))
    androidTestImplementation(libs.androidx.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(libs.androidx.junit)
    debugImplementation(libs.androidx.compose.ui.test.manifest)
    debugImplementation(libs.androidx.compose.ui.tooling)
}

val buildRustCore by tasks.registering(Exec::class) {
    workingDir = rustProjectDir
    commandLine(
        cargoBin, "ndk",
        "-t", "arm64-v8a",
        "-o", jniLibsOutDir.get().asFile.absolutePath,
        "build"
    )
}

val generateUniFFIBindings by tasks.registering(Exec::class) {
    dependsOn(buildRustCore)
    workingDir = rustProjectDir
    val soFile = jniLibsOutDir.get().file("arm64-v8a/libcore_engine.so").asFile.absolutePath
    commandLine(
        cargoBin, "run", "--bin", "uniffi-bindgen",
        "generate", "--library", soFile,
        "--language", "kotlin",
        "--out-dir", uniffiOutDir.get().asFile.absolutePath
    )
}

tasks.named("preBuild") {
    dependsOn(generateUniFFIBindings)
}