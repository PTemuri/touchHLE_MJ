# Input recordings and replays

touchHLE can record the touch and accelerometer input an app receives and play it back later in place of real input. A replay plays a round of a game without anyone holding the device, and it plays the same round every time, which makes it usable as a regression test and as a benchmark.

## Options

* `--record-input=FILE` records while the app runs.
* `--replay-input=FILE` plays a recording back. Real touches are ignored during a replay.
* `--exit-after-replay` quits the app when the replay has ended.

A relative `FILE` is resolved against touchHLE's own directory, the one that contains `touchHLE_apps`. On Android, type them into "Other touchHLE options" in the build's Options in the library, or put them in `touchHLE_options.txt` on the app's line.

When a replay ends, touchHLE logs one line:

```
Replay finished: 5563 frames in 94.5 s, frame time average 17.0 ms, 95th percentile 19.0 ms, longest 803.0 ms, CPU time 62.2 s, 7303143 Objective-C messages
```

CPU time is what the whole process used from the first frame to the end; it is left out where touchHLE cannot measure it. See [performance.md](performance.md) for using replays as benchmarks. The number of Objective-C messages the app sent is a quick check that two replays did the same thing: almost any difference in what the app did changes it. In about one replay in ten of 16.0.3 or 2.0.7 it is one more or one fewer than usual, with the same log and the same end; that one message most likely depends on the host's audio playback (see below). A difference of more than one means the round went differently. The count also includes the messages touchHLE's own implementations send, so a change to one of them can change it without changing the round: in stage 9, `appendString:` stopped going through `stringByAppendingString:` and `setString:`, and 12.0.0 now sends 12 messages fewer (12844641) and 16.0.3 1904 fewer (7301239), with the same frames and the same end. The counts are compared between runs of one build; each build's runtime fixes can shift them a little.

## What a recording contains

A recording is a text file. Its second line is the time the app's clock started at. Each input line is stamped with the number of frames the app had presented when the input arrived, and after the colon with the number of times the app had asked for input (events or the accelerometer) since that frame began. Loading a level takes a different time on every run but the same number of frames, so a replay keeps pace with the app and delivers each input at exactly the point where it was recorded.

```
touchHLE input recording 2
clock 1796959469.436592
1221:1 down 0 160.0 320.0
1222:0 up 0 160.0 320.0
5391:1 accel -0.028 0.930 -0.395
5455:0 end
```

Touch co-ordinates are in the app's own points. `accel` lines are written only when the reading changes by more than 0.002. While recording, the app gets the input as the recording stores it, rounded the same way, so that it sees the same values when the recording is replayed. An `end` line is written when the app quits normally; a recording cut short by killing the app ends 300 frames after its last input.

Version 1 recordings, made before the clock was recorded, have no `clock` line and plain frame numbers. They still load; their clock starts at 2025-01-01 00:00 UTC. A replay of one is repeatable, but it is not the round that was originally played.

Start a replay from the same save state the recording started from.

## The deterministic clock

While input is recorded or replayed, the app does not see the host's clock. It sees a clock that starts at the recording's `clock` time, stands still while the app runs and moves only when every thread of the app waits, to the moment the first of them is due to wake. Timers, `sleep`, `gettimeofday`, `NSDate`, `CFAbsoluteTimeGetCurrent`, `mach_absolute_time`, `CACurrentMediaTime` and the rest all read it, so the app's frame timing, its random seeds taken from the time and its timers no longer depend on how fast the device is. The host still waits for each of those moments in real time, so the app runs at its usual speed, and frame times in the replay summary are real.

Each read of the clock by the app moves it on by a microsecond, so that an app which waits for the time to change without sleeping does not wait forever. The same clock supplies the random bits of UUIDs (`CFUUIDCreate`, `-[NSProcessInfo globallyUniqueString]`), and Objective-C dictionaries are enumerated in an order that is the same on every run.

What is still not deterministic: anything decided by the host's audio playback (when an audio queue asks for its next buffer), the score server of [online.md](online.md), and files the app finds on disk from earlier runs. Mega Jump's rounds do not depend on the first two; the replay scripts clear the save.

## Replaying on an Android device

`dev-scripts/replay-on-android.sh <app.ipa> <recording.txt>` installs nothing; it uses the touchHLE build already on the connected device. It clears the app's save data, replays the recording, and prints `PASS` with the summary line, or `FAIL` with the first panic or a timeout. The app is copied to `touchHLE_apps` on the device for the duration and started directly, without the library.

`dev-scripts/replay-mega-jump.sh <directory>` does this for every recording in `tests/mega-jump-recordings`, taking the builds from `<directory>/<version>/*.ipa`. Game files are not part of this repository.

```
$ dev-scripts/replay-mega-jump.sh ~/mega-jump-builds
PASS com.getsetgames.megajump 12.0.0: Replay finished: 5892 frames in 99.5 s, frame time average 16.9 ms, 95th percentile 21.2 ms, longest 909.3 ms, CPU time 64.5 s, 12844653 Objective-C messages
```

## The Mega Jump recordings

The recordings in `tests/mega-jump-recordings` each start a round from a fresh save and let it run until the Game Over screen. They were made on a Samsung Galaxy S22 standing upright, with scripted taps, so the tilt input in them is nearly constant. Each replay ends the same way as the round that was recorded:

| Build | Frames | Game Over screen |
| --- | --- | --- |
| 2.0.2 | 7439 | score 1867 |
| 2.0.7 | 5914 | score 2012 |
| 12.0.0 | 5892 | score 9347 |
| 16.0.3 | 5563 | score 1,842 |

## Finding use-after-free bugs

`--zombie-objects` keeps deallocated Objective-C objects around instead of reusing their memory at once. A message sent to one stops touchHLE with the object's class, the message, and where the object was allocated and released:

```
Message "count" sent to deallocated object 0x36493600 of class "_touchHLE_NSMutableArray". It was allocated at 0x3361d0 (-[CCDirector calculateDeltaTime]+0x20) and released at 0x3361d0 (-[CCDirector calculateDeltaTime]+0x20).
```

"Allocated at" is the place in the app that called into touchHLE when the object was allocated: usually a message such as `alloc`, or a function such as `CFArrayCreate`. "Released at" is the place in the app whose call brought the object's reference count to zero: a `release`, or the `drain` of the autorelease pool that released it. Each place is a return address, followed by up to three of its callers where the app's frame pointers lead to them ("called from"); functions that set up no frame of their own hide their callers. Each address is named after the nearest Objective-C method of the app that starts before it, which is a guess for code outside methods, such as C functions. Objects allocated or released by touchHLE outside any call from the app, for example by a timer, show "an unknown place".

Only the most recently deallocated objects are kept, so memory use stays bounded. Combined with a replay this checks a whole round for messages to dead objects without anyone playing it.
