# Known issues

What does not work, or works only partly, in touchHLE_MJ as of December 2026 (after roadmap stage 12), grouped by area. Each item names the Mega Jump versions it affects. The details are in [mega-jump.md](mega-jump.md), [unlocks.md](unlocks.md), [android-app.md](android-app.md) and [online.md](online.md).

## Store and unlocks

* **Characters and worlds whose pictures were a download** cannot be used without help: Rolf, Slartie, Razzle and the seasonal characters, and the world Magica, in 16.0.2 and 16.0.3; the same plus Eterna, Aeria, Redfridge and the hidden seasonal characters in 17.0.4 and 20.0.0. Their pictures came from the game's server, which is gone ([unlockables.md](unlockables.md) marks them "Pictures missing"). For 20.0.0 the opt-in `--borrow-store-art` takes them from a 21.0.4 in the library, all but Pirate Sheldon's; 16.0.x and 17.0.4 downloaded older files that no build at hand carries *(16.0.x: inferred from the catalog, not checked in play)*. 21.0.4 carries all of its own.
* **Mega Point packs** fail as on a device without the App Store (2.0.7 and later). **Free Mega Points** from offers, advertising, Mega Codes and the Facebook "like" (2.0.7 and later) do not pay out; their services are gone. These are left as they are on purpose.
* A character costs far more points than one round earns: around 130 rounds for 1,500 Mega Points, or for 15,000 coins in 2.0.2. That is the game's own economy.

## The game's own servers and social features

* The game's server, `megajump.net`, is not contacted: news shows its offline text (16.0.3), and the Mega Code pages answer "Connection Error" (2.0.7, 12.0.0). A friend's code cannot be typed, because the game puts a text field inside an alert (12.0.0).
* Facebook on the Game Over screen does nothing (16.0.3, 17.0.4). Twitter, email and SHARE hand their text to Android's share sheet instead (16.0.3, 20.0.0, 21.0.4).
* OpenFeint's challenges, friends, chat, invitations and forums are not available and say so (12.0.0 to 21.0.4).
* "Use as remote" and "Use as display" work only between two copies of touchHLE_MJ on one local network, and only between matching versions (both 12.0.0, or both 16.0.x or 17.0.4); a mismatched pair connects and then misbehaves. Between two real copies of touchHLE it has not been tried, only against a test script on a computer ([multiplayer.md](multiplayer.md)). 20.0.0 and 21.0.4 have no button for it.
* The two-player mode, nearby or over the internet, cannot be opened in any version, and as shipped it cannot send a packet even when connected. touchHLE does not implement its peer picker or `GKMatch`. How it could be opened is in [multiplayer.md](multiplayer.md#how-to-unlock-it).
* 17.0.4's weekly rank on the Game Over screen invites a Game Center sign-in that cannot happen.
* Links open in the phone's browser or in whatever app Android picks; the pages are those of 2012 and may be gone (2.0.x, 12.0.0, 16.0.3).

## Display

* As an iPad, 20.0.0 and 21.0.4 lay out the menu at iPhone size in a corner of the screen, so the iPad screen choice is not usable for them.
* In 20.0.0 and 21.0.4, touchHLE places the fill of the game's outlined text about one pixel from where its outline is drawn (measured while finding the stage 12 text fault). No resulting edge was visible on the Galaxy S22 afterwards.

## Sound

* Sound is a little rough in every version. touchHLE's decoding and mixing were measured and found faithful; the game's own samples are low bit-rate AAC and 8-bit or 11 to 22 kHz AIFF. 16.x also asks for a sound file the app does not contain. Only a person can judge by ear: clicks, gaps or stutter would be touchHLE's; a dull, swishy or hissy sound is in the files.

## Scrolling lists

* Store lists in 20.0.0 and 21.0.4 scroll only with a quick swipe: a slow drag does not move them. This is the game's own rule (each move must be longer than a minimum before the list follows), seen in its code; whether a real iPhone felt the same was not checked.

## Score server and widget

* Scores from two devices showing up on each other's leaderboards has not been checked with two devices.
* On Cloudflare's free plan, more than 100,000 requests in a day make the server refuse until the next day; scores posted meanwhile are lost ([online.md](online.md)).
* The high scores widget shows its cards as an Android stack, smaller than the widget, with the next card peeking out behind.

## Android app

* A file in `touchHLE_apps` that touchHLE cannot read is left out of the library without a word.
* On the Android 17 emulator, games copied in with `adb push` were sometimes not listed after a restart; not seen on the Galaxy S22.
* Adding a large file shows a message that cannot be cancelled; leaving the screen while it runs loses the result message.
* No search, sort orders or grouping in the library.
* Checked only on a Galaxy S22 with Android 16 and the Android 17 emulator: not on Android 5.0 to 15, on tablets, with TalkBack or in right-to-left languages.

## Not reproduced

* 16.0.2's end-of-round crash was not seen again in twenty rounds, three of them under `--zombie-objects`, and is closed as not reproduced.
