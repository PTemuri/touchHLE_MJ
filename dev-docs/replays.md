# Input recordings and replays

touchHLE can record the touch and accelerometer input an app receives and play it back later in place of real input. A replay plays a round of a game without anyone holding the device, which makes it usable as a regression test and as a benchmark.

## Options

* `--record-input=FILE` records while the app runs.
* `--replay-input=FILE` plays a recording back. Real touches are ignored during a replay.
* `--exit-after-replay` quits the app when the replay has ended.

A relative `FILE` is resolved against touchHLE's own directory, the one that contains `touchHLE_apps`. On Android, type them into "Other touchHLE options" in the build's Options in the library, or put them in `touchHLE_options.txt` on the app's line.

When a replay ends, touchHLE logs one line:

```
Replay finished: 5055 frames in 85.9 s, frame time average 17.0 ms, 95th percentile 19.4 ms, longest 808.6 ms
```

## What a recording contains

A recording is a text file. Each line is stamped with the number of frames the app had presented when the input arrived, not with the time. Loading a level takes a different time on every run but the same number of frames, so a replay keeps pace with the app.

```
touchHLE input recording 1
1186 down 0 160.0 320.0
1186 up 0 160.0 320.0
4754 accel -0.023 -0.017 -0.999
5055 end
```

Touch co-ordinates are in the app's own points. `accel` lines are written only when the reading changes. An `end` line is written when the app quits normally; a recording cut short by killing the app ends 300 frames after its last input.

Random numbers and the clock are not recorded. A replay repeats what the player did, not necessarily what the game did in response: the same taps can end a round at a different score, or not end it at all. Start a replay from the same save state the recording started from.

## Replaying on an Android device

`dev-scripts/replay-on-android.sh <app.ipa> <recording.txt>` installs nothing; it uses the touchHLE build already on the connected device. It clears the app's save data, replays the recording, and prints `PASS` with the summary line, or `FAIL` with the first panic or a timeout. The app is copied to `touchHLE_apps` on the device for the duration and started directly, without the library.

`dev-scripts/replay-mega-jump.sh <directory>` does this for every recording in `tests/mega-jump-recordings`, taking the builds from `<directory>/<version>/*.ipa`. Game files are not part of this repository.

```
$ dev-scripts/replay-mega-jump.sh ~/mega-jump-builds
PASS com.getsetgames.megajump 12.0.0: Replay finished: 5405 frames in 92.6 s, frame time average 17.1 ms, 95th percentile 19.8 ms, longest 865.0 ms
```

## The Mega Jump recordings

The recordings in `tests/mega-jump-recordings` each start a round from a fresh save and let it run. They were made on a Samsung Galaxy S22 lying flat, with scripted taps, so the tilt input in them is nearly constant.

## Finding use-after-free bugs

`--zombie-objects` keeps deallocated Objective-C objects around instead of reusing their memory at once. A message sent to one stops touchHLE with the object's class and the message:

```
Message "release" sent to deallocated object 0x36468ca0 of class "NSData"
```

Only the most recently deallocated objects are kept, so memory use stays bounded. Combined with a replay this checks a whole round for messages to dead objects without anyone playing it.
