# Dependencies

What touchHLE_MJ depends on, why, and whether it is current. Reviewed in December 2026 (roadmap stage 6). "Latest" means the newest stable release at that time; pre-releases are not used.

## Rust crates

| Crate | Version | Used for | Status |
| --- | --- | --- | --- |
| `hound` | 3.5.1 | Reading WAV files (`AudioFile`) | Latest |
| `symphonia` | 0.6.1 | Decoding MP3, AAC-LC, ALAC, PCM and ADPCM in CAF, AIFF, MP4 and WAV files. Only AAC-LC of the AAC profiles, for patent reasons (see `Cargo.toml`) | Latest |
| `mach_object` | 0.1.17 | Parsing Mach-O executables and libraries. It trusts counts in the file, so the loader checks them first (see [fuzzing.md](fuzzing.md)) | Latest |
| `plist` | 1.10.5 | `Info.plist`, `NSPropertyListSerialization`, keyed archives, property list files the app reads and writes, the keychain file | Latest |
| `nibarchive` | 0.1.0 | NIB files | Latest |
| `zip` | 9.9.0 | Reading `.ipa` files, with deflate only | Latest |
| `quick-xml` | 0.42.0 | `NSXMLParser` | Latest |
| `regex` | 1.13.2 | The ICU regular expression functions (`uregex_*`) | Latest |
| `encoding_rs` | 0.8.44 | Shift JIS and Windows-1252 strings in `NSString` | Latest |
| `aes`, `md-5`, `sha1`, `sha2` | 0.9.4, 0.11.0, 0.11.0, 0.11.3 | CommonCrypto: `CCCrypt`, `CC_MD5`, `CC_SHA1`, `CC_SHA256`, `CCHmac` | Latest |
| `rustls`, `webpki-roots` | 0.23.48, 1.0.12 | HTTPS to the score server ([online.md](online.md)), with the `ring` provider | Latest stable; rustls 0.24 exists only as a development pre-release |
| `uuid` | 1.29.3 | `CFUUIDCreate`, `-[NSProcessInfo globallyUniqueString]` | Latest |
| `corosensei` | 0.3.4 | Coroutines that run the guest's threads | Latest |
| `libc` | 0.2.191 | Host memory mapping and process functions on Unix-like hosts | Latest stable; libc 1.0 exists only as an alpha |
| `rusttype`, `owned_ttf_parser` | 0.9.3, 0.15.2 | Drawing text for `UIFont`, `CGFont` and the app's own fonts | Not updated, see below |
| `sdl2`, `sdl2-sys` | 0.39.0 | Window, input, sensors, OpenGL contexts and audio output; on Android also the app's activity | Latest, with SDL 2.32.10 bundled |
| `jni-sys` | 0.4.1 | Android only: the library screen's calls between Java and Rust | Latest |
| `windows-sys` | 0.101.0 | Windows only: reserving the guest's memory | Latest |
| `cargo-license` | 0.7.0 | Build time: the list of dependencies and licences shown in the app | Latest |
| `cc`, `cmake`, `gl_generator` | 1.13.0, 0.1.58, 0.14.0 | Build time: compiling the C and C++ libraries below, and generating the OpenGL bindings | Latest |
| `libfuzzer-sys` | 0.4 | The fuzz targets in `fuzz/` only | Latest |

Removed in stage 6: `digest`, which was only used for the `Digest` trait that the hash crates re-export, and touchHLE's fork of rust-sdl2, whose one change is now upstream.

`rusttype` and `owned_ttf_parser` are not updated because `rusttype` is no longer developed: 0.9.3 is its last release, and `owned_ttf_parser` has to stay at the version `rusttype` uses (0.15) because touchHLE reads the parsed font through it. Its successor is `ab_glyph`; moving to it means rewriting the text drawing in `src/font.rs` and checking every screen with text again. Nothing is known to be wrong with text drawing today.

All other crates the lock file pulls in are at the newest version their dependents allow (`cargo update --dry-run` changes nothing).

## C and C++ libraries

| Library | Version | Used for | Status |
| --- | --- | --- | --- |
| SDL (`vendor/SDL`) | 2.32.10 | The Java side of the Android app (`SDLActivity`); must match the SDL that `sdl2-sys` bundles | Latest SDL2. SDL3 is not planned (roadmap stage 6) |
| dynarmic (`vendor/dynarmic`) | touchHLE's fork, `e0f6bd9` | Translating the guest's ARM code | Not updated, see below |
| Boost | 1.92.0 | Headers dynarmic needs. `vendor/boost` on Windows and for Android builds, Homebrew on macOS | Latest; 1.93.0 is at release candidate 3 |
| OpenAL Soft (`vendor/openal-soft`) | 1.24.3 | Audio mixing and output behind touchHLE's OpenAL | Not the latest, see below. Its default resampler is a cubic spline instead of the old snapshot's linear interpolation, which costs some CPU time ([performance.md](performance.md)) |
| stb (`vendor/stb`) | `6b5799b`, stb_image 2.34 | Decoding images | Latest |
| PVRTDecompress (`vendor/PVRTDecompress`) | from Imagination's PowerVR SDK | Decoding PVRTC textures | In-tree copy, not reviewed |

OpenAL Soft stays at 1.24.3, the newest release without C++ modules. 1.25.0 and later are written as C++ modules, which the Windows build cannot compile: CMake's Visual Studio generator, as GitHub's Windows runner and the `cmake` crate use it, does not scan for them, and MSVC stops with "could not find module". It may be made to work with another generator or toolset, but that needs a Windows machine to try. 1.24.3 bundles a `fmt` that relies on `<cstdlib>` being included for it, so the Android build includes it explicitly.

dynarmic is touchHLE's fork, which is the original project (merryhime/dynarmic) as of March 2024 plus touchHLE's own updates of its bundled `fmt` and `robin-map` and a fix for clang 20. The original repository no longer exists. A maintained continuation, azahar-emu/dynarmic, has 15 commits since that point. Only one of them changes the code touchHLE runs on Android: the arm64 backend chooses registers round-robin instead of at random, which makes the generated code the same on every run but changes nothing the guest can see. The rest are for the x86-64 backend, the A64 frontend, Windows builds and CMake packaging, and it has turned the bundled libraries into nested git submodules, which the CI checkout would have to fetch too. Moving to it is not worth that today; whether to follow it in future is a decision for the project.

## Android build

| Part | Version | Status |
| --- | --- | --- |
| Android Gradle Plugin | 9.5.3 | Latest |
| Gradle | 9.9.4 | Latest |
| NDK | r30 (30.0.16248370) | Latest stable; r31 is in beta |
| `cargo-ndk` | 4.1.2 | Latest |
| Compile SDK | 37.2 | Latest |
| Target SDK | 37 | Latest |
| Minimum SDK | 21 (Android 5.0) | The first version with 64-bit ARM |

All native libraries in the app (`libtouchHLE.so`, `libSDL2.so`, `libc++_shared.so`) have their segments aligned to 16 KB, and the APK passes `zipalign -c -P 16`, so the app installs and loads on devices with 16 KB memory pages.

## Not reviewed

* The GitHub Actions runner images (`macos-15`, `ubuntu-latest`, `windows-2022`) and actions: newer runner images cannot be tried on this Mac.
* Java code in the app has no dependencies beyond the Android SDK and SDL's Java files.
