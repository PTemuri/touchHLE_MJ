# The Android app

The Android app opens on a library of the games you have added. This page describes what the library does and how it is put together.

## Using it

**Add a game.** Tap "Add game" and choose one or more `.ipa` files from any folder or cloud drive the system file picker can reach. You can also open or share an `.ipa` from another app, such as a file manager, and choose touchHLE. The file is copied into touchHLE's own folder, so the original can be deleted afterwards. A file that is not an app touchHLE can read is refused, and so is an exact copy of a build that is already there.

**Online scores.** "Online" takes the address of a score server and the name to show for your scores. They apply to every game. See [online.md](online.md).

**Play.** Tap a game. Each build of a game is a separate entry, with its version under its name and the time it was last played.

**The ⋮ menu** of an entry, also shown by a long press:

| Action | What it does |
|---|---|
| Options… | Orientation at start, rendering scale, network access and any other touchHLE options, for this build only. |
| Add to home screen | Asks the home screen to pin a shortcut that starts this build directly. The shortcut has the game's own name; its icon is the game's own icon with the version number along the bottom. |
| Rename… | Changes the name shown in the library. Shortcuts keep the game's own name. |
| Delete save data… | Deletes this build's scores, progress and settings. Other builds keep theirs. |
| Remove… | Deletes the game's file from touchHLE's folder, optionally with its save data, and disables its shortcuts. |

Most launchers draw the app's own icon as a small badge on the corner of a pinned shortcut. The version number is kept to the left of the icon so that the badge does not cover it.

When touchHLE cannot start a build, for example because of a misspelt option, it shows the reason in a message.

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
