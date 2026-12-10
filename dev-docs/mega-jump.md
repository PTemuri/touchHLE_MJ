# Mega Jump

Compatibility notes for Mega Jump (Get Set Games, bundle identifier `com.getsetgames.megajump`).

## Tested builds

All builds are unencrypted. Testing was done with the Android build of this branch on a Samsung Galaxy S22 (SM-S901E, Android 16, Adreno 730, native OpenGL ES 1.1).

| Version | Minimum iOS | SDK | Architecture | MD5 | Result |
| --- | --- | --- | --- | --- | --- |
| 2.0 | 3.0 | 3.0 | armv6 | `0965d15786c809c980d96739d5f3ae29` | Playable |
| 2.0.2 | 3.0 | 3.0 | armv6 | `1debe02a1e379baea816bd6c1523073c` | Playable |
| 2.0.7 | 3.0 | 4.0 | armv6 | `b882f4ba61b41791f5e4b153c71338a5` | Playable |
| 12.0.0 | 3.0 | 4.2 | armv6 | `1e44cf3c4f37e2788d23cdb10f70c98b` | Playable |
| 16.0.2 | 3.0 | 5.0 | armv6 | `9933e2275d0fbf970a4e37e7f1b11519` | Main menu only |
| 17.0.4 | 4.3 | 6.0 | armv7 | `c83e7cc0e5e7cfcdd93ee31a615af93c` | Does not start |
| 20.0.0 | 4.3 | 6.1 | armv7 | `a43996e5fde2851af1867b5bcab09df4` | Does not start |
| 21.0.4 | 5.0 | 8.3 | armv7 | `af5bdf67c2465352066c433a1404028c` | Does not start |

What "Playable" covers:

* 2.0, 2.0.2: main menu, player selection, level start, coin collection and scoring.
* 2.0.7: main menu, stage select, a full round and the Game Over screen.
* 12.0.0: first-launch feature screen, main menu, settings bar, store, stage select, several rounds in a row and the Game Over screen. High scores persist between launches.

Remaining problems:

* 16.0.2: the stage select screen finishes loading but none of its sprites are drawn. They come from `.pvr.ccz` texture atlases, which upload without errors.
* 17.0.4, 20.0.0: built with ARC. They stop at the first call to `objc_release`.
* 21.0.4: stops at the first call to `dispatch_once`.
* 17.0.4 and later need the blocks runtime, Grand Central Dispatch and the ARC runtime functions, none of which exist in touchHLE.

## Behaviour

* The game runs as if the device were offline. HTTP requests fail with an error and socket connections stay pending, so no network traffic leaves the device.
* OpenFeint, Facebook, Tapjoy, ShareKit, PlayHaven and Flurry are replaced by fake classes. Leaderboards, achievements, sharing and promotional screens do nothing.
* Tilt control uses the device accelerometer.
* `--scale-hack=N` raises the rendering resolution. `--device-family=iPad` has no effect, the game is iPhone-only.

## Fixes

Geometry and rendering:

* `CGPointFromString`, `CGSizeFromString` and `CGRectFromString` accept strings without spaces, as written by sprite sheet tools (`{{257,779},{104,30}}`). Without this every atlas sprite had a zero size.
* `UIImagePNGRepresentation`, backed by a PNG encoder in `image.rs`. cocos2d converts every JPEG texture through it.
* `CGFontCreateWithFontName`, `CGFontGetCapHeight`, `CGFontGetXHeight`. The FontLabel library used by early versions draws all text through `CGFont`.
* `-[UIFont fontName]`, `-[UIFont pointSize]`.

UIKit:

* `UIScreenDidConnectNotification`, `UIScreenDidDisconnectNotification`, `UIScreenModeDidChangeNotification`.
* `UIToolbar`, `UINavigationBar`, `UIBarButtonItem`, `UINavigationItem`, `UITableView` and `UITableViewCell` exist as non-drawing classes, enough for NIB decoding and for code that creates them.
* `-[UIWebView initWithCoder:]`.
* `-[UIApplication statusBarFrame]`.
* `+[UIView setAnimationBeginsFromCurrentState:]`.
* `-[UILabel setAdjustsFontSizeToFitWidth:]` no longer asserts.

Foundation:

* `-[NSObject methodForSelector:]`, `+[NSObject instanceMethodForSelector:]`, `-[NSObject methodSignatureForSelector:]`.
* `-[NSObject performSelector:onThread:withObject:waitUntilDone:]`.
* `NSOperation` and `NSOperationQueue`. Queued operations are started on the main run loop.
* `+[NSThread mainThread]`.
* `-[NSSet mutableCopyWithZone:]`.
* `-[NSMutableString replaceOccurrencesOfString:withString:options:range:]`, and string replacement accepts `NSLiteralSearch` and `NSBackwardsSearch`.
* `+[NSCharacterSet alphanumericCharacterSet]`, `+[NSCharacterSet letterCharacterSet]`.
* `-[NSError description]`, `-[NSError domain]`, `-[NSError userInfo]`.
* `+[NSValue valueWithNonretainedObject:]`, `-[NSValue nonretainedObjectValue]`.
* `-[NSScanner scanLongLong:]`.
* `-[NSFileHandle truncateFileAtOffset:]`.
* `+[NSBundle bundleForClass:]`.
* `-[NSURLCache initWithMemoryCapacity:diskCapacity:diskPath:]`, `+[NSURLCache setSharedURLCache:]`.
* Strings are deallocated when the current autorelease pool drains instead of immediately. The game passes a sprite frame name to `-[CCSpriteFrameCache removeSpriteFrameByName:]` after removing it from the `CCArray` that held the last reference to it.

Core Foundation and CFNetwork:

* `CFHostCreateWithName`, `CFStreamCreatePairWithSocketToCFHost`, `CFStreamCreatePairWithSocketToHost` and the read and write stream functions used with them. The streams open and then stay in the opening state.
* `CFRunLoopRun`, `CFRunLoopStop`, `CFRunLoopSourceCreate`, `CFRunLoopAddSource`, `CFRunLoopRemoveSource`.
* `CFDictionaryGetValueIfPresent`.
* `CFURLCreateStringByAddingPercentEscapes`.
* `CFStringConvertEncodingToIANACharSetName`.
* `CFMakeCollectable`.
* `SCNetworkReachabilityScheduleWithRunLoop`, `SCNetworkReachabilityUnscheduleFromRunLoop`.

Audio:

* AIFF files with 8-bit and 16-bit big-endian PCM are decoded.
* `kExtAudioFileProperty_FileLengthFrames` for `ExtAudioFileGetProperty`.

libc and the dynamic linker:

* `srand48`, `drand48`, `lrand48`, `mrand48`.
* `CCHmac` for SHA-1 and MD5.
* `access()` accepts combined mode bits.
* `TMPDIR` is set, which SQLite needs for its temporary files.
* `dlsym` resolves exported constants as well as functions.
* `_dyld_image_count`, `_dyld_get_image_header`, `_dyld_get_image_name`.

Third-party SDKs:

* OpenFeint service classes (`OF…Service`), ShareKit (`SHK…`) and PlayHaven (`PH…`, `PlayHaven`) are replaced by fake classes, like the SDKs touchHLE already handles this way.
