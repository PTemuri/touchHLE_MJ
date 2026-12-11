# Fuzzing and sanitizers

The file parsers that read what comes with an app have fuzz targets in `fuzz/`, built with AddressSanitizer. They need a nightly Rust toolchain and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```
rustup toolchain install nightly
cargo install cargo-fuzz
```

## Fuzz targets

| Target | What it reads |
| --- | --- |
| `mach_o` | Mach-O executables and libraries, thin or fat, loaded into a fresh guest memory |
| `plist` | Property lists, binary and XML, and writing them back |
| `ipa` | `.ipa` archives: the zip, the bundle's `Info.plist` and icon, and the file tree touchHLE builds from them |
| `image` | Images decoded by stb_image, and the PNG encoder |
| `audio` | Audio files decoded by hound and Symphonia, read to the end |

The targets call the functions in `src/fuzzing.rs`, which exist only with the `fuzzing` feature.

The Mach-O loader rejects binaries it does not support by panicking, so a panic is not a finding for the `mach_o` target; memory errors, hangs and running out of memory are. For the other targets any panic is a finding.

## Running

```
dev-scripts/fuzz.sh [seconds per target] [target ...]
```

runs each target for the given time (default 60 seconds) and prints `CLEAN` or `FAIL` with the first error. Inputs that fail are saved in `fuzz/artifacts/<target>/`; run one again with `cargo +nightly fuzz run -O --target-dir target/fuzz <target> <file>`. Starting files can be put in `fuzz/corpus/<target>/`, and the corpus grows there as the fuzzer finds new paths. Neither directory is in git: the useful starting files are the game's own, which cannot be.

The script also builds the C code with AddressSanitizer and coverage, so stb_image is checked and guided like the Rust code. Apple's clang marks its objects with a version check that the Rust AddressSanitizer runtime does not provide; `-mllvm -asan-guard-against-version-mismatch=0` turns it off. C++ code (dynarmic, OpenAL Soft) is not instrumented; none of the targets reaches it.

## Unit tests under AddressSanitizer

```
CMAKE_POLICY_VERSION_MINIMUM=3.5 RUSTFLAGS=-Zsanitizer=address RUSTDOCFLAGS=-Zsanitizer=address \
    cargo +nightly test -Zbuild-std --target aarch64-apple-darwin --target-dir target/asan -- --skip test_app
```

## What was found

The first runs, in December 2026, found:

* `Image::from_bytes` read a null pointer as a C string when stb_image failed without giving a reason.
* The bundle's file tree panicked on a damaged zip entry, a name that is not UTF-8, a path with `..`, or a file where a directory was expected.
* `mach_object` allocates for counts it reads from load commands and for repeated rebase and bind opcodes before checking them, so a damaged binary could make it allocate gigabytes. The loader now checks those counts first.
* A fat binary whose slice is the whole file made the loader recurse until the stack ran out.

After the fixes each target ran clean for ten minutes, and the unit tests ran clean under AddressSanitizer.

## Not covered

* The emulator itself has not run under a sanitizer. On a Mac that means opening its window; on an Android device it needs a hardware-assisted AddressSanitizer build of the app, which has not been tried.
* Formats parsed with a running app, such as NIB files, keyed archives and fonts, have no fuzz targets.
