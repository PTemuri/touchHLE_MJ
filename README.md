# touchHLE_MJ: touchHLE for Mega Jump

This is a fork of [touchHLE](https://github.com/touchHLE/touchHLE), the high-level emulator for early iOS apps. It has one focus: running [Mega Jump](https://en.wikipedia.org/wiki/Mega_Jump) (Get Set Games, 2010) well.

Android builds of this fork, for Mega Jump only, are on this repository's [Releases](https://github.com/PTemuri/touchHLE_MJ/releases) page; see [dev-docs/releases.md](dev-docs/releases.md). They contain no game files.

Everything that makes this possible is touchHLE. If you are looking for the emulator itself, for other games, or for touchHLE's own releases, go to the original project:

* Source code: <https://github.com/touchHLE/touchHLE>
* Website, downloads and FAQ: <https://touchhle.org/>
* App compatibility database: <https://appdb.touchhle.org/>
* General usage instructions: [touchHLE's README](https://github.com/touchHLE/touchHLE#readme)

## Status

Current state of each tested Mega Jump version. This table is kept up to date as work continues.

| Version | Minimum iOS | Result | Notes |
| --- | --- | --- | --- |
| 2.0 | 3.0 | Playable | Menu, level start, coins and scoring |
| 2.0.2 | 3.0 | Playable | Menu, full round, Game Over |
| 2.0.7 | 3.0 | Playable | Menu, stage select, full round, Game Over |
| 12.0.0 | 3.0 | Playable | Menu, store, settings, stage select, repeated rounds, saved high scores |
| 16.0.2 | 3.0 | Playable | Menu, stage select, store, repeated rounds, results screen |
| 16.0.3 | 3.0 | Playable | Menu, stage select, full round, results screen |
| 17.0.4 | 4.3 | Playable | Menu, stage select, full round, Game Over |
| 20.0.0 | 4.3 | Playable | Menu, full round, score screen, sharing |
| 21.0.4 | 5.0 | Playable | Menu, full round, score screen, sharing |

[dev-docs/mega-jump.md](dev-docs/mega-jump.md) has the tested builds with their checksums, what works in each of them, and the full list of fixes.

[dev-docs/known-issues.md](dev-docs/known-issues.md) lists what does not work yet, by area and version. [dev-docs/versions.md](dev-docs/versions.md) describes how the versions of Mega Jump differ, and [dev-docs/unlockables.md](dev-docs/unlockables.md) what each of them sells.

[dev-docs/roadmap.md](dev-docs/roadmap.md) is the plan of work for this fork.

[dev-docs/replays.md](dev-docs/replays.md) explains input recordings, unattended replays and the option for finding use-after-free bugs.

The Android build of the most recently finished roadmap stage is attached to the newest pre-release on the [releases page](https://github.com/PTemuri/touchHLE_MJ/releases). It contains no game files.

On Android the app opens on a library: add `.ipa` files from any folder, set options per build, and put a shortcut to a build on the home screen. [dev-docs/android-app.md](dev-docs/android-app.md) describes it.

The game runs as if the device were offline: Mega Point packs fail as they would without a connection, and the game's own news and referral codes give their offline messages. Characters and worlds that cost real money, or that the game's store hides, are sold for the game's own points instead ([dev-docs/unlocks.md](dev-docs/unlocks.md)). Sharing a score hands the text to Android's share sheet. Leaderboards and achievements work against a small score server that you run yourself, at home or on Cloudflare's free plan: [dev-docs/online.md](dev-docs/online.md).

## What is different from touchHLE

* The missing system functions, classes and constants that Mega Jump needs. They are listed in [dev-docs/mega-jump.md](dev-docs/mega-jump.md).
* Dependencies, Android SDK levels and build tooling are updated to current versions. [dev-docs/building.md](dev-docs/building.md) describes how to build.

* The Android app has a library of games in place of the app picker, with per-build options and home screen shortcuts.
* Input can be recorded and replayed, and a debugging option reports messages sent to freed objects.

On a computer, build it yourself, then use it exactly like touchHLE: put the decrypted `.ipa` file or `.app` bundle in the `touchHLE_apps` directory and pick it in the app picker.

## Contributing

**Contributions belong in the original project.** If you want to improve touchHLE, fix a bug in it or add support for an app, please take it to [touchHLE/touchHLE](https://github.com/touchHLE/touchHLE) and follow its [contribution guide](https://github.com/touchHLE/touchHLE/blob/trunk/CONTRIBUTING.md) and [code of conduct](https://github.com/touchHLE/touchHLE/blob/trunk/CODE_OF_CONDUCT.md).

This fork only accepts issues and pull requests that are about Mega Jump, and only when they cannot go into the original project for some reason. Anything else will be closed with a pointer to touchHLE.

The changes made in this fork have not been through touchHLE's review and do not meet its contribution rules. Please do not submit them to touchHLE or copy them into a contribution there.

## Important disclaimer

This fork is not affiliated with or endorsed by the touchHLE project, Get Set Games or Apple Inc in any way. iPhone, iOS, iPod, iPod touch and iPad are trademarks of Apple Inc in the United States and other countries.

Only use it to emulate software you have obtained legally.

# License

touchHLE © 2023–2026 touchHLE project contributors.

The source code of touchHLE itself (not its dependencies) is licensed under the Mozilla Public License, version 2.0.

Due to license compatibility concerns, binaries are under the GNU General Public License version 3 or later.

For a best effort listing of all licenses of dependencies, build touchHLE and pass the `--copyright` flag when running it, or click the “Copyright info” button in the app picker.

Please note that different licensing terms apply to the bundled dynamic libraries (in `touchHLE_dylibs/`) and fonts (in `touchHLE_fonts/`). Please consult the respective directories for more information.

# Thanks

We stand on the shoulders of giants. Thank you to:

* Everyone who has contributed to the project or supported any of its contributors financially.
* The authors of and contributors to the many libraries used by this project: [dynarmic](https://github.com/merryhime/dynarmic), [rust-macho](https://github.com/flier/rust-macho), [SDL](https://libsdl.org/), [rust-sdl2](https://github.com/Rust-SDL2/rust-sdl2), [stb\_image](https://github.com/nothings/stb), Imagination Technologies' [PVRTC decompressor](https://github.com/powervr-graphics/Native_SDK/blob/master/framework/PVRCore/texture/PVRTDecompress.cpp), [openal-soft](https://github.com/kcat/openal-soft), [hound](https://github.com/ruuda/hound), [Symphonia](https://github.com/pdeljanov/Symphonia), [RustType](https://gitlab.redox-os.org/redox-os/rusttype), [the Liberation fonts](https://github.com/liberationfonts/liberation-fonts), [the Noto CJK fonts](https://github.com/googlefonts/noto-cjk), [rust-plist](https://github.com/ebarnard/rust-plist), [nibarchive](https://github.com/michaelwright235/nibarchive), [quick-xml](https://github.com/tafia/quick-xml), [gl-rs](https://github.com/brendanzab/gl-rs), [cargo-license](https://github.com/onur/cargo-license), [cc-rs](https://github.com/rust-lang/cc-rs), [cmake-rs](https://github.com/rust-lang/cmake-rs), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [md-5 and sha1](https://github.com/RustCrypto/hashes), [encoding_rs](https://github.com/hsivonen/encoding_rs), [corosensei](https://github.com/Amanieu/corosensei), [uuid](https://github.com/uuid-rs/uuid) and the Rust standard library.
* The Skyline emulator project (RIP), for [writing the tedious boilerplate needed to replace file management on newer Android versions](https://github.com/skyline-emu/skyline/blob/dc20a615275f66bee20a4fd851ef0231daca4f14/app/src/main/java/emu/skyline/provider/DocumentsProvider.kt).
* The [Rust project](https://www.rust-lang.org/) generally.
* The various people out there who've documented the iOS platform, officially or otherwise. Much of this documentation is linked to within this codebase!
* The iOS hacking/jailbreaking community.
* The Free Software Foundation, for making libgcc and libstdc++ copyleft and therefore saving this project from ABI hell.
* The National Security Agency of the United States of America, for [Ghidra](https://ghidra-sre.org/).
* [GerritForge](http://www.gerritforge.com/) for providing free Gerrit hosting to the general public, including us.
* The many contributors to [Gerrit](https://www.gerritcodereview.com/).
* Many friends who took an interest in the project and gave suggestions and encouragement.
* Developers of early iOS apps. What treasures you created!
* Apple, and NeXT before them, for creating such fantastic platforms.

# Thanks to touchHLE

This fork exists only because of touchHLE. Thank you to [hikari\_no\_yume](https://hikari.noyu.me/), who created the project, to [ciciplusplus](https://github.com/ciciplusplus) and to [everyone who has contributed to touchHLE](https://github.com/touchHLE/touchHLE/graphs/contributors) for years of careful work on the emulator this fork builds on.
