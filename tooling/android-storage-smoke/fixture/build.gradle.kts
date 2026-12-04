/* SPDX-License-Identifier: GPL-3.0-or-later */
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "io.github.boburning.rabbitden.storagesmoke"
    compileSdk = 36
    buildToolsVersion = "35.0.1"

    defaultConfig {
        applicationId = namespace
        minSdk = 35
        targetSdk = 35
        versionCode = 1
        versionName = "1"
        ndk.abiFilters += "x86_64"
    }

    sourceSets.named("main") {
        manifest.srcFile("../AndroidManifest.xml")
        jniLibs.srcDir(providers.gradleProperty("smokeJniLibsDir").orElse("jniLibs"))
    }

    packaging.jniLibs {
        useLegacyPackaging = false
        // Keep the exact Cargo artifact; the host verifies its bytes and ELF alignment.
        keepDebugSymbols += "**/librabbitden_storage_smoke.so"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions.jvmTarget = JvmTarget.JVM_17
    sourceSets.named("main") {
        kotlin.setSrcDirs(listOf("..", "../../../apps/desktop/src-tauri/android-library/android/src/main/java"))
        kotlin.include("StorageSmokeActivity.kt", "InventoryCursorSmoke.kt", "ProviderInventoryCursor.kt")
    }
}

tasks.named("preBuild") {
    doFirst {
        val nativeDirectory = providers.gradleProperty("smokeJniLibsDir").orNull
        check(nativeDirectory != null && file("$nativeDirectory/x86_64/librabbitden_storage_smoke.so").isFile) {
            "Build the Rust fixture with run.sh, or set smokeJniLibsDir to its staged JNI directory."
        }
    }
}
