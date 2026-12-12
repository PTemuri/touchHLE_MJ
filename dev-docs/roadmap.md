# Roadmap

Planned work for this fork, in the order it is meant to be done. Each stage lists what it covers and when it counts as finished. The current per-version state is in the [README](../README.md#status) and in [mega-jump.md](mega-jump.md).

## 0. Repository pages and continuous builds

Make the pages GitHub shows for this repository describe the fork instead of repeating touchHLE's, and build each finished stage.

* `CONTRIBUTING.md`: contributions go to [touchHLE](https://github.com/touchHLE/touchHLE). This fork takes only Mega Jump issues and pull requests that cannot go there. Link to touchHLE's own contribution rules instead of copying them.
* `CODE_OF_CONDUCT.md`: short statement for this fork with a link to touchHLE's.
* `.github/ISSUE_TEMPLATE`: one Mega Jump bug template (game version, device, touchHLE build, log file); everything else points to touchHLE's issue tracker.
* Repository description, topics and website link; default branch `megajump-fixes`.
* Links inside the app (the `touchHLE.org` button, copyright pages) keep pointing at touchHLE, with a line identifying the fork.
* Run the build workflow for `megajump-fixes` (it only runs for `trunk` today) and attach the Android build as a pre-release. A build runs when a `stage-N` tag is pushed at the end of a roadmap stage, or when started by hand from the Actions page; ordinary pushes do not start one.
* Sign those builds with one stable key kept in repository secrets, so that a new build installs over the previous one without losing the games and saves.

Finished when no page on the repository reads as if this were the touchHLE project itself, and every stage tag produces a build that installs over the previous one.

## 1. Mega Jump up to version 16

Covers every build up to and including the 16.x series, minor versions included.

* 16.0.2: a full round through the results screen, then store, settings and repeated rounds.
* Look for further unencrypted builds of 16.x and earlier, and add each one to the tested table with its checksum.
* Separate save data per build. Today all builds with the same bundle identifier share one sandbox, so switching versions mixes their saves.
* Regression runs after each change on a reduced set: 2.0.2, 2.0.7, 12.0.0 and one 16.0.x build. 2.0 is close enough to 2.0.2, and 16.0.2 to 16.0.3, to be left out of routine runs.
* Manual checks on a device: audible sound and tilt control in each build.

Finished when every available build up to 16.x is listed as Playable with a full round, progress saved across launches, no crash in menus reachable offline, and the manual checks done.

## 2. Replays and debugging aids

Every later stage needs regression runs across all playable builds. Today a run is scripted taps and someone reading screenshots.

* Input recording and replay: touch and accelerometer, timed by frame number.
* A command that replays a recording unattended and reports whether it ran to its end without a crash, with frame times.
* One recorded round per playable build, kept with the tests.
* A debugging mode that keeps freed Objective-C objects as zombies and reports any message sent to them.

Finished when the regression run for all playable builds is one command with a pass or fail result. See [replays.md](replays.md).

## 3. Android interface

* Library of added apps: name, version, icon, last played, with one entry per build.
* Add `.ipa` files from any folder through the system file picker, and by opening an `.ipa` from another app.
* Per-app options in the interface instead of editing `touchHLE_options.txt`.
* Remove, rename and reset-save actions.
* An icon of the fork's own for the app, in place of the plain red placeholder that unofficial builds of touchHLE carry.
* Home screen shortcuts: an "Add to home screen" action that pins a shortcut which starts one build directly, without showing the library. The shortcut carries the app's own name, and its icon is the app's own icon with the version number along the bottom, so several builds of one game can sit side by side.

Finished when a new user can install the app, add a game, change its options and put it on the home screen without a file manager or a text editor.

## 4. Online features

* Start with leaderboards, one Mega Jump version first.
* Map what each version talks to: OpenFeint (2.x to 16.x), Game Center (12.x and later), the game's own `megajump.net` endpoints.
* Replace the faked OpenFeint and Game Kit score classes with host implementations that talk to a small score service.
* Local server first. Basic protection: per-install key, signed submissions, server-side limits on score and rate.
* Then compare free hosting options, and make the server ready for the best fit: Cloudflare Workers with D1, with encrypted connections in touchHLE's client.
* Before any public hosting, write down what is stored (names, scores, install keys), for how long, and how a player removes it.
* The game's original network requests stay off; only the replacement service is reachable.

Finished when two devices on the same network see each other's scores in the game's own leaderboard screen. See [online.md](online.md).

## 5. Performance and sanitizing

* Frame time and CPU profiling on the device for each playable build, using the recorded rounds as benchmarks.
* Reproducible replays: record the clock along with the input and give the app a clock that does not depend on the host's speed, so that a replay plays the same round every time (random seeds come from the clock) and frame times can be compared between builds.
* Allocation and release history in the freed-object report of `--zombie-objects`.
* Sanitizer builds of the host code and fuzzing of the file parsers (Mach-O, plist, zip, images, audio).
* Optimise what profiling shows.

Finished when each playable build has a recorded baseline and the sanitizer and fuzzing runs are clean.

Done in December 2026 for the routine builds (2.0.2, 2.0.7, 12.0.0, 16.0.3): replays play the recorded round ([replays.md](replays.md)), the baselines and profile are in [performance.md](performance.md), and the fuzzing and sanitizer runs in [fuzzing.md](fuzzing.md). The emulator itself has not yet run under a sanitizer; that needs a hardware-assisted AddressSanitizer build of the Android app.

## 6. Maintenance

* Dependency review: remove unused crates, update the rest, record why each one is needed.
* SDL: update SDL2 to its latest release. SDL3 is not planned; revisit only when a feature needs it, since the move would touch windowing, input, sensors and audio.
* dynarmic, Boost and OpenAL Soft updates.
* Android: build against the latest SDK, keep the minimum version low, 16 KB page size support, tests on more devices and Android versions.

Finished when every dependency is current or has a written reason not to be, and the app runs on the oldest and newest supported Android versions.

Done in December 2026, apart from one check: every dependency is current or has a written reason not to be ([dependencies.md](dependencies.md)), and the effect on CPU time is in [performance.md](performance.md). The app runs on Android 16 (the Galaxy S22), and on an Android 17 emulator with 16 KB pages it starts and runs the game's own start-up, but the emulator's OpenGL ES 1.1 cannot show the game (software rendering cannot make its frame buffer, and the host GPU path crashes in the emulator's driver). The oldest supported version, Android 5.0, has not been checked: the 64-bit ARM images for Android 5.0 and 7.0 hang at boot in the emulator on this Mac, so it needs a real device.

## 7. Android app, second round

* Send an `.ipa` from one device to another through the system share sheet.
* Whatever the first interface round left open.
* "Forget me" for the score server in the interface.

Done in December 2026: "Share…" in a game's menu, and "Forget me…" in "Online", which uses the signed forget request that both servers already had, so neither server changed. The review of the library fixed long names, large text, theme changes and the light theme's system bars; what it left is listed under "Known gaps" in [android-app.md](android-app.md). Sharing was checked up to the share sheet on the Galaxy S22 and by sharing to touchHLE itself; sending to a second device has not been tried, because there is none.

## 8. Release

* Release builds from the workflow and signing key set up in stage 0.
* Version numbering that shows both the touchHLE base and the fork revision.
* Release notes with the supported Mega Jump versions; no game files in the repository or the releases.
* Licence texts in the app and on the release page (source under MPL 2.0, binaries under GPL 3 or later).

Prepared in December 2026, waiting for the first release tag: a tag `v<touchHLE version>-mj<N>` makes a full release with the notes from `release-notes/<tag>.md`, the APK and both licence texts; the version shows the touchHLE base and the fork's revision everywhere, `versionCode` rises with every commit, and the app has About and Licences screens. See [releases.md](releases.md). The notes for `v0.3.0-mj1` are written; the release itself is made by pushing that tag.

## 9. Mega Jump 17 and later, with their screen sizes

These two belong together: the builds from 17 on need new runtime subsystems, and they are the ones that ship high-resolution art.

Runtime, in this order:

1. Blocks runtime (`_Block_copy`, `_Block_release`, block descriptors). Done in stage 4, with `dispatch_async` to the main queue.
2. ARC entry points (`objc_retain`, `objc_release`, `objc_storeStrong`, the autorelease-return functions).
3. Grand Central Dispatch (`dispatch_once`, `dispatch_async`, main and global queues, groups, `dispatch_after`). 17.0.4 and 20.0.0 need up to here.
4. For 21.0.4: weak references, dispatch sources and semaphores, runtime class creation, associated objects, and the iOS 5 to 8 classes it uses (`NSJSONSerialization`, `NSURLSession`, `AVPlayer`, gesture recognizers, `UIAlertController`).
5. Look for the last released version and any other unencrypted builds from 17 on.

Screen sizes:

* iPhone 4 (640×960 at scale 2): `UIScreen.scale`, `contentScaleFactor`, `@2x` and `-hd` asset selection, layer and touch scaling.
* iPhone 5 (640×1136) for builds that ship `Default-568h` launch images.
* iPad for the universal builds.
* Choice of device per app in the options, with a sensible default per build.

High-resolution game art ships only in 20.0.0 and 21.0.4 (`-hd` atlases, iPad and 568h assets). Builds up to 16.x have at most a few `@2x` interface images, so device emulation changes little for them beyond what `--scale-hack` already does.

Finished when 17.0.4, 20.0.0 and 21.0.4 are Playable, and a build with high-resolution assets renders them at native scale with touch input lined up.

Done in December 2026, apart from the iPad: 17.0.4, 20.0.0 and 21.0.4 are Playable, each with a recorded round, and 20.0.0 and 21.0.4 run by default on an emulated iPhone 5 with their `-hd` art at native resolution and touch lined up. The runtime (items 1 to 4) is in place; see [mega-jump.md](mega-jump.md) for every addition. The iPhone 4 and iPhone 5 screens and the per-game device choice exist (`--device=`, and Device in the library's Options). The iPad screen runs the universal builds but they lay out at iPhone size in a corner, so it is not usable yet. Item 5 found no other builds: no listing of other versions turned up during the work. Still missing in the newer builds: Core Graphics paths and strokes (accepted, drawn as nothing) and the game's own font.

## 10. Links, score settings and score views

* Opening a link must not end the game. Today every link the game opens (the Facebook, Twitter and YouTube buttons, and any other `openURL:`) goes to the device's browser and touchHLE exits, as apps of that time expected. Open the browser and keep the game alive, so that coming back resumes it.
* One score server address and player name for everything, which a single app can override. On Android the "Online" setting already applies to every game; add the override to a game's Options. Give computers a global setting too, where today the address is passed per run or per app.
* A high-scores screen in the Android app: the leaderboards from the server for each app and version in the library, on a generic background, without starting the game.
* A resizable home screen widget for Android that shows high scores, with a choice of which apps and versions it covers, and a swipe left or right to move between them.
* Research which locations and characters can be unlocked in the game as it runs today, and which are locked behind the store and the advertising that cannot be reached. Write the result down per version, with what it would take to make each one reachable.
* Research integration with Google Play Games: what can and cannot be done without registering a separate app there, and whether the player's Play Games name and avatar can be used so that the name need not be typed in by hand.

Finished when a tapped link comes back to a running game, a server set once serves every build and can be overridden for one, scores can be read in the app and on the home screen without starting a game, and the unlock and Play Games research is written up under `dev-docs`.

Done in December 2026. A link or web page a game opens goes to the device's browser, and touchHLE suspends the game with its sound paused until it comes back (checked on the Galaxy S22 with 12.0.0's YouTube button). The score server and name set in "Online" serve every build and a build's Options can override them (checked with two local servers); computers take a `*` line in `touchHLE_options.txt`. The library's "Scores" screen and the resizable "High scores" widget read the leaderboards without starting a game, using the existing requests, so neither server changed; the widget steps with ◀ and ▶, because launchers keep sideways swipes. The research is in [unlocks.md](unlocks.md) and [play-games.md](play-games.md).

## 11. What is still missing in the game

Everything known to be missing in the playable builds that no earlier stage covers. Each item ends either working or written down as deliberately left out.

* Mega Points: nothing can be bought, because price lookups fail as on an offline device, and "FREE MP!" has no videos or offers to earn from. What to do follows from the unlock research in stage 10.
* The game's own server: Mega Code referral codes in 12.0.0 and the news in 16.x need `megajump.net`. Decide whether to answer them locally.
* Sharing a score to Facebook or Twitter, and the email button on the Game Over screen.
* Web pages that stay blank: the "get set" page in 2.0.x, the offers page behind "FREE MP!", and "MORE!" in 2.0.7, which does nothing at all.
* Achievements: not kept by the score server and not shown.
* OpenFeint beyond leaderboards: challenges, friends, announcements and the dashboard itself.
* Multiplayer, and "Use as remote" and "Use as display" in 12.0.0 and later, which search forever because there are no device-to-device sessions (`GKSession`, `GKMatch`).
* Text set in the game's `BRLNSB.TTF` falls back to the system font.
* The cause of the end-of-round crash seen in 16.0.2, which has not been reproduced. If it comes back under `--zombie-objects`, the report now says where the freed object was allocated and released.
* Sound is a little rough. Find out whether that is the emulator (mixing, resampling, late buffers) or the game's own low-quality samples.
* Checks never made or needing a person: the music and sound toggles; what the Mega Code screen of 12.0.0 shows; the deeper store and stage select screens of 2.0.x; leaderboards in 2.0 and 16.0.2; two devices seeing each other's scores.

Done in December 2026. The game's alerts now show as Android dialogs, so purchases end with the game's own offline answer: payments fail as on a device that cannot reach the App Store. Mega Points, offers, hidden catalog items and anything else that changes the economy are left for the user to decide ([unlocks.md](unlocks.md)). `megajump.net` is not contacted: the news and Mega Code screens give the game's offline messages. Twitter, email and the share sheets of 20.0.0 and 21.0.4 hand their text to Android's share sheet; Facebook in 16.0.3 and 17.0.4 does nothing, because the game posts only after its own Facebook sign-in. Web pages open in the browser and leave a note on the game's page, and sign-in pages are not opened. Achievements are kept by the score server (Python server, Worker and protocol test changed) and shown in the game and under Scores. OpenFeint's other pages, multiplayer and "Use as remote" or "Use as display" say they are not available. The game's own fonts are used, and Core Graphics draws paths, strokes, text outlines and shadows. Sound was traced to the game's low-bitrate and 8-bit samples, with no fault found in touchHLE. The 16.0.2 crash was not reproduced in twenty rounds and is closed. The toggles, Mega Code screens, 2.0.x store and leaderboards in 2.0 and 16.0.2 were checked by script; two devices and the sound by ear are left to a person. The iPad layout of 20.0.0 and 21.0.4 was not reached. Details are in [mega-jump.md](mega-jump.md).

## 12. Unlocks, widget swipe and reference lists

* Make the unreachable characters and worlds reachable: what costs real money is priced in the game's own points instead, and items the bundled catalog hides are offered. This reverses the choice made in stage 11 to leave the economy alone.
* A table of the unlockable things in each version: characters, worlds, stages, power-ups and anything else, with its price and how it is unlocked.
* The high scores widget changes with a swipe instead of buttons; up and down is acceptable if a launcher keeps sideways swipes for itself.
* Deploy the score server update that keeps achievements.
* Find and fix the font fault or visual artifact on the leaderboards screen.
* A list of the major changes between the versions of Mega Jump.
* A list of known issues, written at the end of the stage.

Finished when every character and world of each version can be had by playing, the widget is swiped, the live score server keeps achievements, the leaderboards screen draws cleanly, and the three lists are under `dev-docs`.

Done in December 2026, apart from the characters and worlds of 16.0.x and 17.0.4 whose pictures were a download. 2.0.2's three App Store characters cost 15,000 coins from its coin bank, and 21.0.4's 29 hidden characters are offered at their catalog price (1,500 Mega Points for the one without a price); the rule and the checks are in [unlocks.md](unlocks.md), and `--original-store` (a check box in the Options) turns it off. In 16.0.x to 20.0.0 the hidden and some visible characters and worlds need pictures the game downloaded from its server, which are not in those apps. For 20.0.0 the opt-in `--borrow-store-art` copies them from a 21.0.4 in the library where the download checksums match (36 of 37; checked by buying and playing Redford P.I.); 16.0.x and 17.0.4 downloaded older files, which match nothing at hand, so theirs stay out of reach. Buying in 20.0.0's and 21.0.4's store lists needed message forwarding and key-value observing of the app's own setters, without which a touch on an item stopped touchHLE and a list showed only its first four items. The font fault was premultiplied pixels whose color exceeded their alpha by one step after gamma encoding: the game divides by alpha in 8 bits, so white text turned black in patches, in the store, the buttons and the score digits of 20.0.0 and 21.0.4. The leaderboard screens of touchHLE (16.0.3), the Scores screen and the widget draw cleanly. The widget is a stack of cards swiped up and down (checked on the Android 17 emulator). The score server update was deployed by the parent session. The lists are [unlockables.md](unlockables.md), [versions.md](versions.md) and [known-issues.md](known-issues.md).

## 13. Multiplayer and remote play

Mega Jump has a two-player mode and, from 12.0.0 on, "Use as remote" and "Use as display", where one device shows the game and another steers it. Both are built on GameKit: `GKSession` for devices near each other, and `GKMatch` with Game Center's matchmaking for play over the internet. touchHLE has neither, so these entries only say that they are not available.

In this order:

1. Find out how the game uses them: which messages the two sides exchange, in which versions, and whether both sides must run the same version. Write it down under `dev-docs`.
2. Nearby play: a `GKSession` that finds another touchHLE on the same network and carries the game's data over an ordinary network connection, with no server. "Use as remote" and "Use as display" first, then the two-player mode.
3. Research where to host a service for matches over the internet. The score server answers one request at a time and keeps no connection open, so it is not a fit as it stands. Compare what its present host offers for long-lived connections with other hosts: price, limits and what happens when a limit is reached, latency, how much there is to run, and whether players can host it themselves. Write the result up with a recommendation before anything is built.
4. Play over the internet: `GKMatch` and the matchmaking screen on top of the chosen service: pairing two players, invitations by player name, and relaying the game's data.

Out of scope: a game in touchHLE playing against the game on a real iPhone or iPad.

Finished when two devices running touchHLE_MJ on one network can use one as the display and the other as the remote, and can play a two-player round against each other; the hosting research is written up; and, if the research finds a host worth using, two devices on different networks can be paired and play a round.

Done in December 2026 as far as the game allows ([multiplayer.md](multiplayer.md)). The remote control pairs with `GKSession` and sends small packets whose format is written down; 12.0.0 and 16.0.x/17.0.4 use different packet numbers, so both devices must run the same generation. touchHLE's `GKSession` now finds and connects to other copies of touchHLE on the local network over UDP and TCP, only once the player chooses "Use as remote" or "Use as display". Checked on the Galaxy S22 against a test script on the Mac in both roles, with 16.0.3, 17.0.4 and 12.0.0; not yet between two real devices, since only one phone is at hand and the emulators cannot draw the game. The two-player mode turned out to be unreachable in every version (no menu entry leads to it), and it is the only user of `GKMatch`, so internet play has nothing in the game to serve. The hosting research recommends building no service now, and Cloudflare Durable Objects on the existing account (free for a few hundred rounds a day, then $5 a month) if the hidden mode is ever opened. 20.0.0 and 21.0.4 contain the remote control but have no button for it.
