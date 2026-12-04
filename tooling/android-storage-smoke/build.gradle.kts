/* SPDX-License-Identifier: GPL-3.0-or-later */
plugins {
    id("com.android.application") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.3.21" apply false
}

subprojects {
    providers.gradleProperty("smokeBuildDir").orNull?.let {
        layout.buildDirectory.set(file("$it/$name"))
    }
    dependencyLocking {
        lockAllConfigurations()
    }
}
