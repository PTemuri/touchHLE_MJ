# The Android app

The Android app opens on a library of the games you have added. This page describes what the library does and how it is put together.

## Using it

**Add a game.** Tap "Add game" and choose one or more `.ipa` files from any folder or cloud drive the system file picker can reach. You can also open or share an `.ipa` from another app, such as a file manager, and choose touchHLE. The file is copied into touchHLE's own folder, so the original can be deleted afterwards. A file that is not an app touchHLE can read is refused, and so is an exact copy of a build that is already there.

**Online scores.** "Online" takes the address of a score server and the name to show for your scores. They apply to every game; a build's Options can give it another server or name. See [online.md](online.md). "Forget me…" in the same dialog asks that server to delete your player and every score this copy of touchHLE has posted there, and then forgets the identity the server gave it. It does nothing to other servers. If the request fails, nothing is deleted on either side and it can be tried again.

**Play.** Tap a game. Each build of a game is a separate entry, with its version under its name and the time it was last played.

**High scores.** "Scores" shows the leaderboards of every build in the library from its score server, best of all time or of this week, and your achievements in each, without starting a game. Your own scores are highlighted. It is drawn over a background of its own, with no game's pictures.

**Sharing.** When a game shares a score to Twitter or Facebook, by email or with iOS's share sheet, the text and link go to Android's share sheet, where you choose an app or close it. touchHLE posts and sends nothing itself.

**Links.** When a game opens a link or a web page, the page opens in the device's browser and the game waits, with its sound paused. Coming back to touchHLE resumes it where it was. The same happens when touchHLE goes to the background for any other reason, such as the Home button.

**The ⋮ menu** of an entry, also shown by a long press:

| Action | What it does |
|---|---|
| Options… | Device (iPhone, iPhone 4, iPhone 5 or iPad, or the one chosen for the game), orientation at start, rendering scale, network access, whether locked characters and worlds are sold for points and whether another build's pictures are used for downloadable ones ([unlocks.md](unlocks.md)), a score server and player name for this build in place of those in "Online", and any other touchHLE options, for this build only. |
| Add to home screen | Asks the home screen to pin a shortcut that starts this build directly. The shortcut has the game's own name; its icon is the game's own icon with the version number along the bottom. |
| Share… | Hands the game's `.ipa` file to the system share sheet, for example to send it to another device with Quick Share. On a device with touchHLE_MJ, opening the received file and choosing touchHLE adds it to the library. |
| Rename… | Changes the name shown in the library. Shortcuts keep the game's own name. |
| Delete save data… | Deletes this build's scores, progress and settings. Other builds keep theirs. |
| Remove… | Deletes the game's file from touchHLE's folder, optionally with its save data, and disables its shortcuts. |

**The app icon's menu.** A long press on touchHLE_MJ's own icon on the home screen lists "Options for …" for the four builds played most recently. Each opens the library at that build's options. The list is brought up to date whenever the library is opened or a game is started. Android gives apps no way to add entries to the long-press menu of a pinned shortcut; that menu belongs to the home screen.

Most launchers draw the app's own icon as a small badge on the corner of a pinned shortcut. The version number is kept to the left of the icon so that the badge does not cover it.

When touchHLE cannot start a build, for example because of a misspelt option, it shows the reason in a message.

**The high scores widget.** Add "High scores" from the home screen's widget list. It asks which builds to show, then shows their leaderboards as a stack of cards; swiping up or down brings the next one, and tapping a card or the bottom line opens the high scores screen. It can be resized in both directions and fetches the scores about once an hour, and again whenever the score settings change. The swipe is vertical because launchers keep sideways swipes on the home screen for turning pages; a `StackView`, the one collection widget that swipes, swipes up and down.

**About and licences.** The line at the bottom of the library shows touchHLE_MJ's version. Tapping it shows the version, the touchHLE release it is based on and the licences; "Licences" there lists the copyright notices and licences of everything the app contains, followed by the full Mozilla Public License 2.0 and GNU General Public License 3. See [releases.md](releases.md) for how versions are numbered.

## Known gaps

What the library still lacks or does roughly, noted in the review of stage 7:

* A file in `touchHLE_apps` that touchHLE cannot read is left out of the library without a word. It should be listed with the reason, like a refused import.
* On the Android 17 emulator, a game copied into `touchHLE_apps` with `adb push` was not listed after the emulator had been restarted, by this build and by the stage 6 build alike. The file was readable and nothing was logged. Not seen on the Galaxy S22; not explained.
* Adding a large file shows a message that cannot be cancelled, and leaving the screen while it runs loses the result message (the file is still added).
* No search, other sort orders or grouping of the builds of one game; with many games the list is long.
* Text and layout have been checked with the system font at 1.1 and 2.0 times, in portrait and landscape, and in both themes, on one phone. Tablets, TalkBack and right-to-left languages have not been checked.

## Files

Everything is under `Android/data/org.touchhle.android/files` on the device's storage (`org.touchhle.android.unofficial` for builds made from this fork), which file managers and `adb` can reach.

| Path | Contents |
|---|---|
| `touchHLE_apps/` | The games. Files copied here by hand appear in the library too. |
| `touchHLE_sandbox/<bundle id>_<version>/` | Save data of one build. |
| `touchHLE_options.txt` | Options per bundle identifier, as in touchHLE. They apply to every build of a game; the options set in the library are added on top and win. |
| `touchHLE_log.txt` | Log of the last run. |

Names, last-played times and per-build options chosen in the library are kept in the app's private preferences, keyed by the game's file name.

## How it works

* `LibraryActivity` is the launcher activity. It is plain Android framework code with no support libraries.
* The name, version, bundle identifier and icon of each game come from touchHLE's own bundle code through one JNI function, `Bundle::summary_from_host_path` behind `AppBundle.nativeSummary`. Results are cached per file.
* The emulator, `MainActivity`, runs in a process of its own (`:emulator`). The library starts it with the game's file name and options as intent extras, which `MainActivity.getArguments()` turns into touchHLE's command line. Starting a game ends whatever the emulator process was running before.
* Shortcuts point at `LaunchActivity`, which looks up the build's current options and starts the emulator the same way.
* The "Options for …" entries are dynamic shortcuts (`Shortcuts.refresh`) whose intent opens `LibraryActivity` with the action `org.touchhle.android.action.OPTIONS` and the game's file name in the `app` extra.
* "Share…" offers the file through `DocumentsProvider`, the same provider that shows touchHLE's folder in the system file picker, as a document URI with a read grant for the app that receives it. touchHLE itself is left out of the share sheet.
* "Forget me…" calls the Rust score client through a second JNI function, `ScoreServer.nativeForget`, so that the request is signed and sent exactly as the games send theirs.
* The library follows the system's light or dark theme on Android 10 and later, and is drawn again when it changes. With large text the buttons move below the title.
* Started without extras, `MainActivity` shows touchHLE's original app picker.

For scripts, a build can be started from a computer without touching the screen:

```
adb shell am start -n org.touchhle.android.unofficial/org.touchhle.android.MainActivity \
    --es app "Mega Jump 16.0.3.ipa" --es options "--scale-hack=2"
```

`app` is a file name in `touchHLE_apps`. `options` is optional.

## The icon

`res/icon_unofficial.png` is the fork's icon: a handset in the style of the first iPhones with an arrow jumping out of its screen. It is drawn for this fork and rendered from `res/icon_unofficial.svg`. It contains no artwork from Mega Jump or from Apple. touchHLE's own icon stays reserved for touchHLE's official builds.

To render it again after editing the SVG on macOS:

```
sips -s format png res/icon_unofficial.svg --out res/icon_unofficial.png
```
