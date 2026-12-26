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
            jniLibs.directories.add(jniLibsOutDir.get().asFile.absolutePath)
            java.directories.add(uniffiOutDir.get().asFile.absolutePath)
            kotlin.directories.add(uniffiOutDir.get().asFile.absolutePath)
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
    implementation(libs.androidx.lifecycle.viewmodel.ktx)
    implementation(libs.kotlinx.coroutines.android)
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
    val sdkDirProvider = androidComponents.sdkComponents.sdkDirectory
    val outPath = jniLibsOutDir.get().asFile.absolutePath

    doFirst {
        val sdkDir = sdkDirProvider.get().asFile
        val ndkDir = File(sdkDir, "ndk").listFiles()
            ?.filter { it.isDirectory && !it.name.startsWith(".") }
            ?.maxByOrNull { it.name }
            ?: error("No NDK folder found in ${sdkDir}/ndk")

        environment("ANDROID_NDK_ROOT", ndkDir.absolutePath)
        environment("ANDROID_NDK_HOME", ndkDir.absolutePath)
    }

    commandLine(
        cargoBin, "ndk",
        "-t", "arm64-v8a",
        "-P", "26",
        "-o", outPath,
        "build"
    )

    doLast {
        val sdkDir = sdkDirProvider.get().asFile
        val ndkDir = File(sdkDir, "ndk").listFiles()
            ?.filter { it.isDirectory && !it.name.startsWith(".") }
            ?.maxByOrNull { it.name }!!

        val libcShared = File(
            ndkDir,
            "toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
        )
        libcShared.copyTo(File(outPath, "arm64-v8a/libc++_shared.so"), overwrite = true)
    }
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