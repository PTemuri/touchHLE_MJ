/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Parts of this file are derived from SDL 2's Android project template, which
 * has a different license. Please see vendor/SDL/LICENSE.txt for details.
 */
import org.gradle.nativeplatform.platform.internal.DefaultNativePlatform
import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    id("com.android.application") version("9.5.3")
}

abstract class CargoNdkTask @Inject constructor(
    private val execOperations: ExecOperations,
    private val fileSystemOperations: FileSystemOperations,
) : DefaultTask() {
    @get:Internal
    abstract val workspaceDir: DirectoryProperty

    @get:Internal
    abstract val ndkDir: DirectoryProperty

    @get:Input
    abstract val abi: Property<String>

    @get:Input
    abstract val rustTarget: Property<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Input
    abstract val release: Property<Boolean>

    @get:Input
    abstract val cargoBuildArguments: ListProperty<String>

    @get:Input
    abstract val cargoEnv: MapProperty<String, String>

    @get:Input
    abstract val extraLibraries: ListProperty<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val workspace = workspaceDir.get().asFile
        val ndk = ndkDir.get().asFile
        val profile = if (release.get()) "release" else "debug"
        val profileDir = workspace.resolve("target/${rustTarget.get()}/$profile")
        profileDir.resolve("deps").mkdirs()

        val command = mutableListOf(
            "cargo", "ndk",
            "--target", abi.get(),
            "--platform", minSdk.get().toString(),
            "--output-dir", outputDir.get().asFile.absolutePath,
            "build",
        )
        if (release.get()) {
            command.add("--release")
        }
        command.addAll(cargoBuildArguments.get())

        execOperations.exec {
            workingDir = workspace
            environment("ANDROID_NDK", ndk.absolutePath)
            environment("ANDROID_NDK_HOME", ndk.absolutePath)
            environment("ANDROID_NDK_ROOT", ndk.absolutePath)
            environment(cargoEnv.get())
            commandLine(command)
        }

        fileSystemOperations.copy {
            from(profileDir)
            include(extraLibraries.get())
            into(outputDir.get().dir(abi.get()))
        }
    }
}

fun runTouchHLEVersionTool(wantBranding: Boolean): String {
    val output = providers.exec {
        commandLine("cargo", "run", "--package", "touchHLE_version")
        if (wantBranding) {
            args("--", "--branding")
        }
    }.standardOutput.asText.get().trim()

    return output
}

fun getTouchHLEBranding(): String {
    return runTouchHLEVersionTool(/* wantBranding: */ true)
}

fun getTouchHLEVersionName(): String {
    return runTouchHLEVersionTool(/* wantBranding: */ false)
}

// The number of commits up to the one being built, so that every build made
// later from this branch, and therefore every release, has a higher number.
fun getVersionCode(): Int {
    return providers.exec {
        commandLine("git", "rev-list", "--count", "HEAD")
    }.standardOutput.asText.get().trim().toInt()
}

fun join(prefix: String, separator: String, branding: String): String {
    return if (branding.isEmpty()) prefix else prefix + separator + branding
}

android {
    ndkVersion = "30.0.16248370"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    buildFeatures {
        buildConfig = true
        resValues = true
    }
    defaultConfig {
        val branding = getTouchHLEBranding()
        applicationId = "org.touchhle.android"
        if (!branding.isEmpty()) {
            applicationIdSuffix = branding.lowercase()
        }
        resValue("string", "app_name", join("touchHLE", " ", branding))
        buildConfigField("String", "APP_NAME", "\"${join("touchHLE", " ", branding)}\"")
        manifestPlaceholders["icon"] = join("@drawable/icon", "_", branding.lowercase())
        buildConfigField("int", "APP_ICON", join("R.drawable.icon", "_", branding.lowercase()))
        versionName = join(getTouchHLEVersionName(), " ", branding)
        versionCode = getVersionCode()

        minSdk = 21 // first version with AArch64
        targetSdk = 37
        externalNativeBuild {
            ndkBuild {
                arguments("APP_PLATFORM=android-21")
                // abiFilters 'armeabi-v7a', 'arm64-v8a', 'x86', 'x86_64'
                // Only 'arm64-v8a' and 'x86_64' are supported by dynarmic
                // and hence touchHLE. The 'x86_64' build works, but the main
                // use for that would be the emulator in Android Studio, and
                // its OpenGL ES implementations don't seem to work properly
                // with touchHLE, so we disable it to reduce build time and
                // avoid shipping stuff we haven't meaningfully tested.
                // Make sure this matches the cargoNdk targets below.
                abiFilters("arm64-v8a")
            }
        }
    }
    // The target JVM version must be the same for Java and Kotlin.
    compileOptions {
        sourceCompatibility(JavaVersion.VERSION_11)
        targetCompatibility(JavaVersion.VERSION_11)
    }
    val releaseKeystore = System.getenv("TOUCHHLE_KEYSTORE_FILE")
    val haveReleaseKeystore = !releaseKeystore.isNullOrEmpty()
    signingConfigs {
        if (haveReleaseKeystore) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("TOUCHHLE_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("TOUCHHLE_KEY_ALIAS")
                keyPassword = System.getenv("TOUCHHLE_KEY_PASSWORD")
            }
        }
    }
    buildTypes {
        release {
            signingConfig =
                signingConfigs.getByName(if (haveReleaseKeystore) "release" else "debug")
            isMinifyEnabled = false
            isDebuggable = true // allow use of ADB to manage files, etc
        }
        debug {
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("**/*.so")
            }
            isDebuggable = true
            isJniDebuggable = true
        }
    }

    sourceSets {
        getByName("main") {
            java.directories.add("${rootDir.parentFile}/vendor/SDL/android-project/app/src/main/java")
        }
    }

    if (!project.hasProperty("EXCLUDE_NATIVE_LIBS")) {
        externalNativeBuild {
            ndkBuild {
                path("jni/Android.mk")
            }
        }
    }

    lint {
        abortOnError = false
    }
    namespace = "org.touchhle.android"
}

androidComponents {
    onVariants { variant ->
        val variantName = variant.name.replaceFirstChar { char ->
            if (char.isLowerCase()) char.titlecase() else char.toString()
        }
        val workspace = rootDir.parentFile
        val ndkDirectory = androidComponents.sdkComponents.ndkDirectory

        val cargoNdkTask = tasks.register<CargoNdkTask>("buildCargoNdk${variantName}") {
            workspaceDir.set(workspace)
            ndkDir.set(ndkDirectory)
            // Make sure this matches the android abiFilters above.
            abi.set("arm64-v8a")
            rustTarget.set("aarch64-linux-android")
            minSdk.set(21)
            release.set(variant.buildType != "debug")
            // The default feature, "static", makes us use static linking for SDL2 and OpenAL Soft.
            // For Android, we need dynamic linking for SDL2, but static linking for OpenAL Soft.
            cargoBuildArguments.set(listOf(
                "--lib",
                "--no-default-features",
                "--features",
                "touchHLE_openal_soft_wrapper/static,sdl2/bundled"
            ))
            extraLibraries.set(listOf("libSDL2.so", "libc++_shared.so"))
            outputDir.set(layout.buildDirectory.dir("cargoNdk/${variant.name}/jniLibs"))
            outputs.upToDateWhen { false }

            val ndkCompatHeader = file("jni/ndk_compat.h").absolutePath
            cargoEnv.put("CFLAGS_aarch64_linux_android", "-include $ndkCompatHeader")
            cargoEnv.put("CMAKE_POLICY_VERSION_MINIMUM", "3.5")

            if (DefaultNativePlatform.host().operatingSystem.isWindows) {
                val binPath =
                    ndkDirectory.get().asFile.toPath().resolve("toolchains/llvm/prebuilt/windows-x86_64/bin")
                val clangPath = binPath.resolve("clang.exe")
                val clangXXPath = binPath.resolve("clang++.exe")

                if (!clangPath.toFile().exists()) {
                    throw GradleException("NDK clang compiler not found at expected location: $clangPath")
                }
                if (!clangXXPath.toFile().exists()) {
                    throw GradleException("NDK clang++ compiler not found at expected location: $clangXXPath")
                }

                cargoEnv.putAll(
                    mapOf(
                        "CC" to clangPath.toString(),
                        "CXX" to clangXXPath.toString(),
                        // The default generator on Windows (Visual Studio) does not respect
                        // the CC and CXX environment variables. Using Ninja ensures that
                        // the specified compilers are used
                        "CMAKE_GENERATOR" to "Ninja",
                    )
                )
            }
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdkTask, CargoNdkTask::outputDir)

        afterEvaluate {
            tasks.named("merge${variantName}Assets").configure {
                dependsOn("externalNativeBuild${variantName}")
            }
        }
    }
}

dependencies {
    implementation(fileTree("libs") {
        include("*.jar")
    })
}
