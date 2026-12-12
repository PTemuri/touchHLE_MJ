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
| 16.0.2 | 3.0 | 5.0 | armv6 | `9933e2275d0fbf970a4e37e7f1b11519` | Playable |
| 16.0.3 | 3.0 | 5.1 | armv6 | `22e960b042d2b54ee4c173c947e812c7` | Playable |
| 17.0.4 | 4.3 | 6.0 | armv7 | `c83e7cc0e5e7cfcdd93ee31a615af93c` | Playable |
| 20.0.0 | 4.3 | 6.1 | armv7 | `a43996e5fde2851af1867b5bcab09df4` | Playable |
| 21.0.4 | 5.0 | 8.3 | armv7 | `af5bdf67c2465352066c433a1404028c` | Playable |

2.0.2, 2.0.7, 12.0.0, 16.0.3, 17.0.4, 20.0.0 and 21.0.4 each have a recorded round (20.0.0 and 21.0.4 on their default iPhone 5 screen) in `tests/mega-jump-recordings` that replays to the same Game Over screen every time ([replays.md](replays.md)). Their frame-time and CPU baselines are in [performance.md](performance.md).

What "Playable" covers:

* 2.0: main menu, level start, coin collection and scoring.
* 2.0.2: main menu, the how-to-play screen, a full round with power-ups and the Game Over screen.
* 2.0.7: main menu, stage select, a full round and the Game Over screen; the "get set" page with its toolbar, and the extras screen with its tabs.
* 12.0.0: first-launch feature screen, main menu, settings bar, store, stage select, several rounds in a row and the Game Over screen. High scores persist between launches.
* 16.0.2: main menu, stage select with the worlds and stages from the bundled catalog, the how-to-play screen, seven rounds in a row, the Game Over screen with coins, high score and weekly rank, and the store pages. The catalog and the high score persist between launches.
* 16.0.3: main menu, settings bar, store pages, help, news, stage select with its world and stage arrows, the how-to-play screen, a full round and the Game Over screen. It differs from 16.0.2 by an added video-advertising SDK and two purchase dialogs.
* 17.0.4: main menu, stage select, the how-to-play screen, a full round and the Game Over screen.
* 20.0.0: main menu, the how-to-play screen, a full round and the score screen.
* 21.0.4: main menu, the how-to-play screen, a full round and the score screen.

Also checked in December 2026 (stage 12): buying 2.0.2's Rosie with coins and 21.0.4's hidden Razzle and Santa Redford with Mega Points, each still owned after a restart; scrolling and buying in 21.0.4's character store; the text of 21.0.4's store buttons and prices and of the score in 20.0.0 and 21.0.4; 16.0.3's leaderboard screen and the library's Scores screen with scores from a local server.

Also checked in December 2026 (stage 11): the store's purchase, "Not Enough MP!" and "FREE MP!" paths in 2.0.2, 2.0.7, 12.0.0 and 16.0.3; 12.0.0's Mega Code pages; 16.0.3's news; Twitter, Facebook and email on 16.0.3's Game Over screen and SHARE on the score screens of 20.0.0 and 21.0.4; the OpenFeint and Game Center buttons with and without a score server, and 16.0.3's achievements screen; "Use as remote"; 12.0.0's music and sound toggles, which keep their setting across a restart; leaderboards in 2.0 and 16.0.2, which post their scores to a score server.

Left out on purpose, or remaining:

* Since stage 12 the characters and worlds that cost real money or that the catalog hides are sold for the game's own points (2.0.2 and 21.0.4; see [unlocks.md](unlocks.md)). The rest of the economy is left as it was: Mega Point packs fail as on a device that cannot reach the App Store, each build in its own way (16.0.3 says "Product is unavailable, please verify your internet connection", 2.0.7 leaves the item locked without a message), and offers pay nothing. Characters and worlds whose pictures were a download from the game's server cannot be had in 16.0.x to 20.0.0.
* "FREE MP!" opens the game's offers page, and a message says that Tapjoy's service has closed. Its "Done" leaves the page.
* The game's own server (`megajump.net`) is not contacted, nor anything in its place. The news says "Connect to the internet to get the latest news", and the Mega Code pages answer with the game's own "Connection Error". A friend's code cannot be typed: the game puts a text field inside its alert, which the system dialog does not show, and the code could not be checked anyway.
* Facebook on the Game Over screen of 16.0.3 and 17.0.4 does nothing. The game posts to Facebook only after signing in through its own copy of Facebook's old SDK, whose sign-in page cannot hand the result back to the app; that SDK is faked. Twitter, email and SHARE hand their text to Android's share sheet instead (see Behaviour).
* OpenFeint's challenges, friends, chat, invitations and forums show a message saying they are not available; the game's "Cancel" or "OK" then leaves them.
* "Use as remote" and "Use as display" work between two copies of touchHLE_MJ on one local network (12.0.0, 16.0.x and 17.0.4; both sides must run 12.0.0, or both 16.0.x or 17.0.4). The two-player mode cannot be opened in any version. See [multiplayer.md](multiplayer.md).
* Links and web pages open in the device's browser, or in the app Android chooses for them (12.0.0's Facebook button opened the Facebook app on the test phone); the game waits, paused, until touchHLE comes back, and its own page then says "The page has opened in the browser." The pages are those of 2012 and may no longer exist.
* Sound: nothing found that touchHLE does wrong. touchHLE decodes the game's AAC effects to within 63–74 dB of Apple's own decoder (`afconvert`), mixes at the phone's 48 kHz with OpenAL Soft's spline resampler in 20 ms periods, and Android's audio log shows no underruns during a round. The game's own samples are the likely cause: the effects are stereo AAC at 64 to 89 kbit/s, the music AAC at 64 and 80 kbit/s, and some loops and voices are 8-bit or 11 to 22 kHz AIFF ("get set, go!" is 8-bit at 11 kHz). What to listen for: clicks, gaps or stutter would be touchHLE's; a dull, swishy or hissy sound is in the files. 16.x also asks for `sfx-bootjump.aac`, which the app does not contain, so that sound is silent on an iPhone too.
* 16.0.2's end-of-round crash was not seen again: twenty rounds in all, the last three in a row under `--zombie-objects` on the same save. It is closed as not reproduced.
* 17.0.4: the weekly rank on the Game Over screen invites the player to log in to Game Center. Nothing happens when it is left alone.
* 20.0.0 and 21.0.4 as an iPad: see Behaviour.
* Only a person can check: scores from two devices showing up on each other's leaderboards, and the sound by ear.

## Behaviour

* The game runs as if the device were offline. HTTP requests fail with an error and socket connections stay pending, so no network traffic leaves the device. The one exception is the score server of [online.md](online.md), if you set one.
* OpenFeint, Facebook (with Get Set Games' own wrappers of it), Tapjoy, ShareKit, PlayHaven, Flurry, Crittercism and Vungle are replaced by fake classes, and `NSClassFromString` reports Google's AdMob classes as absent. With a score server set, leaderboards and achievements work through them (see [online.md](online.md)); without one, the OpenFeint and Game Center screens say so.
* The game's alerts ("Not Enough MP!", "Purchase Failed", "Connection Error", the rating prompt) are shown as Android dialogs with the game's own text and buttons.
* Sharing: Twitter's and the Social framework's compose sheets, the mail sheet and iOS 6's activity sheet hand their text and link to Android's share sheet, and the game is told the sheet was cancelled. touchHLE posts and sends nothing itself.
* 16.0.2 takes its list of worlds, stages and characters from the catalog of OpenFeint's store add-on (`OFXStore`). That add-on is real code in the app and is started when the game initialises OpenFeint. It reads the catalog from `ofx_offline_config.zip` inside the app bundle, so no network is involved. Price lookups and purchases through StoreKit fail as they do on a device that cannot reach the App Store.
* Each version of an app has its own sandbox directory, named after the bundle identifier and the version (`com.getsetgames.megajump_16.0.2`), so builds installed side by side keep separate saves. If a directory named after the bundle identifier alone exists from an earlier touchHLE, its documents and library are copied into the new directory the first time a version runs.
* Keychain items are kept in `Library/Keychains/touchHLE_keychain.plist` inside the app's sandbox. OpenFeint stores the keys of its encrypted save files there.
* The app picker shows each app's version under its name and sorts builds of the same app by version. On Android a library screen takes the picker's place; see [android-app.md](android-app.md).
* Tilt control uses the device accelerometer.
* `--scale-hack=N` raises the rendering resolution.
* Screens: `--device=` chooses the original iPhone (320×480 points), the iPhone 4 (the same at scale 2), the iPhone 5 (320×568 at scale 2) or the iPad, and the library's Options offer the same choice. Builds with an iPhone 5 launch image (20.0.0 and 21.0.4) get the iPhone 5 by default and draw their high-resolution `-hd` art at the phone's native resolution on the taller screen; the rest get the original iPhone. On a Retina screen an app that asks for it gets a drawable at twice the resolution: views keep their `contentScaleFactor`, layers their `contentsScale`, and composition works at the screen's scale. Up to 17.0.4 the game is iPhone-only and has no high-resolution art, so the iPhone 4 only makes it sharper where it draws text itself.
* 20.0.0 and 21.0.4 are universal, but as an iPad they lay out the menu at iPhone size in a corner of the screen, so the iPad choice is not usable for them yet.

## Fixes

Geometry and rendering:

* `CGPointFromString`, `CGSizeFromString` and `CGRectFromString` accept strings without spaces, as written by sprite sheet tools (`{{257,779},{104,30}}`). Without this every atlas sprite had a zero size.
* `UIImagePNGRepresentation`, backed by a PNG encoder in `image.rs`. cocos2d converts every JPEG texture through it.
* `CGFontCreateWithFontName`, `CGFontGetCapHeight`, `CGFontGetXHeight`. The FontLabel library used by early versions draws all text through `CGFont`.
* `-[UIFont fontName]`, `-[UIFont pointSize]`.
* Core Graphics paths, from a context's own path functions and from `CGPath` objects: lines, rectangles, ellipses, arcs, arcs to a point, Bézier curves, filling by the nonzero and even-odd rules, stroking with the line width and stroke color, and clipping to a path. `CGContextSetShadow` and `CGContextSetShadowWithColor` draw a blurred shadow under paths, rectangles and text.
* `UIFont` loads the app's own font files when asked for them by file name or by the names in the font: `BRLNSB.TTF` and `BRLNSR.TTF` (12.0.0 and later) and `BanzaiBros.otf` (20.0.0 and 21.0.4) used to fall back to the system font. Text drawn in a stroking mode gets its outline stroked.

UIKit:

* `UIScreenDidConnectNotification`, `UIScreenDidDisconnectNotification`, `UIScreenModeDidChangeNotification`.
* `UIToolbar`, `UINavigationBar`, `UIBarButtonItem`, `UINavigationItem`, `UITableView` and `UITableViewCell` exist as non-drawing classes, enough for NIB decoding and for code that creates them.
* `-[UIWebView initWithCoder:]`.
* `-[UIApplication statusBarFrame]`.
* `+[UIView setAnimationBeginsFromCurrentState:]`.
* `-[UILabel setAdjustsFontSizeToFitWidth:]` no longer asserts.
* `-[UIApplication sendAction:to:from:forEvent:]`, `+[UIView setAnimationTransition:forView:cache:]`.
* `UIWebView` answers the navigation methods (`canGoBack`, `goBack`, `stopLoading`, `loadHTMLString:baseURL:` and others) without loading anything.
* `GKSession` finds and connects to other copies of touchHLE on the local network ([multiplayer.md](multiplayer.md)).
* `+[UIPasteboard pasteboardWithName:create:]` exists and reports that there is no such pasteboard.
* `UIApplicationDidChangeStatusBarFrameNotification`, `MPMovieDurationAvailableNotification`.
* `UIGraphicsBeginImageContext`, `UIGraphicsBeginImageContextWithOptions`, `UIGraphicsGetImageFromCurrentImageContext`, `UIGraphicsEndImageContext`.
* `UIKeyboardFrameEndUserInfoKey`, `UIWindowLevelNormal`, `UIWindowLevelStatusBar`, `UIWindowLevelAlert`, `UIEdgeInsetsZero`, `UIBackgroundTaskInvalid`, `UIImagePickerControllerOriginalImage`.
* `UIAlertView` is shown as a dialog of the host system, and its delegate is told which button was chosen. While a recording is replayed, its cancel button is chosen without showing anything.
* `UIActivityViewController`, `-[UIViewController presentViewController:animated:completion:]`, `dismissViewControllerAnimated:completion:`, `presentedViewController` and `presentingViewController`.
* `UIWebView` keeps its delegate. A page that opens in the browser leaves a note in the web view; a sign-in page (one that hands a result back to the app through `redirect_uri`) is not opened.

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
* `NSException` and `NSAssertionHandler`. Raising an exception stops the emulator with its name and reason.
* `-[NSObject conformsToProtocol:]`, using the protocol lists of the classes in the app binary.
* `NSCalendar` and `NSDateComponents` for the Gregorian calendar in UTC.
* `-[NSDateFormatter dateFromString:]`, quoted literals in date formats, `-[NSDateFormatter setLocale:]`, `-[NSDateFormatter setFormatterBehavior:]`.
* `NSNumberFormatter` with the decimal, currency, percent and plain styles.
* `NSInvocation` and `NSMethodSignature` handle all scalar argument types.
* `-[NSArray arrayByAddingObject:]`, `-[NSArray arrayByAddingObjectsFromArray:]`; `-[NSArray sortedArrayUsingSelector:]` also on mutable arrays.
* `-[NSData isEqual:]`, `-[NSData hash]`.
* `-[NSDate isEqualToDate:]`, `+[NSTimeZone timeZoneWithAbbreviation:]`.
* `-[NSDictionary keyEnumerator]`.
* `-[NSObject self]`, `-[NSDictionary keysSortedByValueUsingSelector:]`, `-[NSProcessInfo globallyUniqueString]`; dates can be archived with `NSKeyedArchiver`.
* `NSKeyedUnarchiver` decodes the archive's null reference as `nil`. It used to return the string `$null`, which crashed 16.0.3 on its second launch when AdColony read back the state it saves on exit.
* `-[NSString stringByAddingPercentEscapesUsingEncoding:]` escapes what RFC 2396 does not allow in a URL. It used to stop touchHLE on any string that needed escaping, which crashed 2.0.7 when the "get set" button built its web address.
* `UIToolbar` and `UINavigationBar` show their items: bar button items with a title, an image or a system item become buttons that send the item's action, and a navigation bar shows the top item's title. They are flat bars without the gradients of the real ones. The "get set" page of 2.0.x and the offers page behind "FREE MP!" in 12.0.0 and 16.0.3 rely on a "Done" button in such a bar to get back to the menu.
* `-[UIViewController presentModalViewController:animated:]`, `modalViewController`, `parentViewController` and a working `dismissModalViewControllerAnimated:`. The presented view covers the window with no transition. A view controller in a `UINavigationController` has it as its parent. "FREE MP!" crashed without these.
* `-[NSNumber objCType]`, `-[NSString longLongValue]`.
* `-[NSURL path]` for full URLs, `-[NSURL relativePath]`, `-[NSURL standardizedURL]`.
* `-[NSFileManager setAttributes:ofItemAtPath:error:]`; creating a directory at a nil path returns failure.
* Error domain, cookie and authentication constants (`NSURLErrorDomain`, `NSPOSIXErrorDomain`, `NSUnderlyingErrorKey` and others).
* Strings are deallocated when the current autorelease pool drains instead of immediately. The game passes a sprite frame name to `-[CCSpriteFrameCache removeSpriteFrameByName:]` after removing it from the `CCArray` that held the last reference to it.

Core Foundation and CFNetwork:

* `CFHostCreateWithName`, `CFStreamCreatePairWithSocketToCFHost`, `CFStreamCreatePairWithSocketToHost` and the read and write stream functions used with them. The streams open and then stay in the opening state.
* `CFRunLoopRun`, `CFRunLoopStop`, `CFRunLoopSourceCreate`, `CFRunLoopAddSource`, `CFRunLoopRemoveSource`.
* `CFDictionaryGetValueIfPresent`.
* `CFArrayCreate`, `CFArrayRemoveAllValues`, `kCFTypeArrayCallBacks`, and `CFArrayCreateMutable` with callbacks.
* CFNetwork stream property, proxy and error domain constants.
* `CFURLCreateStringByAddingPercentEscapes`.
* `CFStringConvertEncodingToIANACharSetName`.
* `CFMakeCollectable`.
* `SCNetworkReachabilityScheduleWithRunLoop`, `SCNetworkReachabilityUnscheduleFromRunLoop`.

Audio:

* AIFF files with 8-bit and 16-bit big-endian PCM are decoded.
* `kExtAudioFileProperty_FileLengthFrames` for `ExtAudioFileGetProperty`.

Security and StoreKit:

* The Security framework: `SecItemAdd`, `SecItemCopyMatching`, `SecItemUpdate`, `SecItemDelete`, `SecRandomCopyBytes` and the `kSec…` constants they use.
* `CCCrypt` for AES in CBC and ECB mode with optional PKCS#7 padding; `CC_SHA1_Init`, `CC_SHA1_Update`, `CC_SHA1_Final`, `CC_SHA256`.
* `SKProductsRequest` can be created and started. It reports failure to its delegate.
* `SKPaymentQueue`, `SKPayment`, `SKMutablePayment` and `SKPaymentTransaction`: payments are allowed and each fails with "Cannot connect to iTunes Store", as on a device that cannot reach the App Store; restoring purchases fails the same way.
* Twitter's `TWTweetComposeViewController`, the Social framework's `SLComposeViewController` and Message UI's `MFMailComposeViewController` hand their text to the system's share sheet. 16.0.3's Twitter button crashed for want of the first.
* Game Kit: `GKAchievement`, `GKSession` over the local network, and `GKMatchRequest` and `GKMatchmakerViewController`, which say that matches over the internet are not available.

Objective-C runtime:

* `class_getName`, `class_createInstance`, `objc_lookUpClass`, `sel_getName`, `objc_exception_throw`, `objc_enumerationMutation`.

ICU:

* `uregex_open`, `uregex_clone`, `uregex_close`, `uregex_setText`, `uregex_reset`, `uregex_find`, `uregex_findNext`, `uregex_groupCount`, `uregex_start`, `uregex_end`, `uregex_appendReplacement`, `uregex_appendTail`, `u_strlen`, `u_errorName`. Matching is done by the Rust `regex` crate, so patterns with look-around, back-references or possessive quantifiers are rejected as syntax errors.

libc and the dynamic linker:

* `srand48`, `drand48`, `lrand48`, `mrand48`.
* `OSSpinLockLock`, `OSSpinLockTry`, `OSSpinLockUnlock`.
* `CCHmac` for SHA-1 and MD5.
* `access()` accepts combined mode bits.
* `TMPDIR` is set, which SQLite needs for its temporary files.
* `dlsym` resolves exported constants as well as functions.
* `_dyld_image_count`, `_dyld_get_image_header`, `_dyld_get_image_name`.

Third-party SDKs:

* OpenFeint service classes (`OF…Service`), ShareKit (`SHK…`) and PlayHaven (`PH…`, `PlayHaven`) are replaced by fake classes, like the SDKs touchHLE already handles this way.
* When an app initialises the faked `OpenFeint` class, the `OFXStore` add-on is initialised with the same settings if the app contains it.
* The `Crittercism` crash reporter, Vungle's `VGVunglePub`, from 20.0.0 the `Kiip` rewards SDK, and in 21.0.4 Fabric and Crashlytics are replaced by fake classes. Only their entry classes are faked: the rest of each SDK stays in the app, unused.
* `NSClassFromString` returns nil for `GADRequest` and `GADAdView`, which 17.0.4 looks for to find out whether AdMob is linked in.
* Get Set Games' Facebook wrappers (`GSGFacebook…`, `GSGFB…`) are faked too: their sign-in dialog could never finish and, invisible, blocked the Game Over screen of 16.0.3.
* Tapjoy's offer wall and OpenFeint's dashboard pages other than the leaderboards and achievements say that their service has closed. OpenFeint's achievement calls report achievements to the score server.

Runtime for 17.0.4 and later (built with ARC, the stack protector and Grand Central Dispatch):

* ARC: `objc_retain`, `objc_release`, `objc_autorelease`, `objc_retainAutorelease`, `objc_autoreleaseReturnValue`, `objc_retainAutoreleaseReturnValue`, `objc_retainAutoreleasedReturnValue`, `objc_retainBlock`, `objc_storeStrong`.
* `___stack_chk_guard` and `__stack_chk_fail`.
* Grand Central Dispatch in `src/libc/dispatch.rs`: the main and global queues, created queues and their labels, `dispatch_async`, `dispatch_sync`, `dispatch_after` and their `_f` forms, `dispatch_once`, `dispatch_time`, and groups (`create`, `enter`, `leave`, `async`, `notify`, `wait`). Every queue runs its work on the main thread: asynchronous work on a later turn of the main run loop, in order, and `dispatch_sync` at once. `dispatch_group_wait` runs the group's waiting work itself rather than block the only thread that could run it.
* Blocks given to Foundation and UIKit: `enumerateObjectsUsingBlock:`, `enumerateObjectsWithOptions:usingBlock:`, `indexOfObjectPassingTest:`, `sortedArrayUsingComparator:` and `sortUsingComparator:` on arrays, `enumerateKeysAndObjectsUsingBlock:` on dictionaries, and UIView's `animateWithDuration:` methods, which animate as `beginAnimations:` does and run the completion block when the animation's time is up.
* CommonCrypto: `CCHmacInit`, `CCHmacUpdate` and `CCHmacFinal`, HMAC with SHA-256, SHA-384 and SHA-512, and `CC_SHA512`.
* AdSupport's `ASIdentifierManager` (no shared manager), `NSUbiquitousKeyValueStore` (no default store, so apps fall back to their local settings), `-[UIDevice identifierForVendor]` (nil, as iOS documents for a device that is not ready), `-[UIApplication canOpenURL:]` (only web addresses) and `enabledRemoteNotificationTypes` (none).
* `setxattr` does nothing and reports success; apps use it to keep files out of iCloud backups. `statfs` answers for any existing path, not only for the Documents folder. `if_nametoindex` finds no interfaces.
* Constants the later builds link against: notification names and keys of UIKit, AVFoundation, Media Player, Foundation and the iCloud store, `kCAGravityResize`, `kCLLocationAccuracyHundredMeters`, `UIScrollViewDecelerationRateNormal` and `Fast`, and StoreKit's `SKStoreProductParameterITunesItemIdentifier`.

Foundation, found through 17.0.4:

* `-[NSString dataUsingEncoding:]` no longer counts the C string terminator as part of the data. The JSON parser in 17.0.4 rejected the store catalog because of that extra byte, so the stage select never opened.
* `-[NSMutableString appendString:]` appends in place. Building the store catalog's 168 KB checksum text one piece at a time used to copy the whole string on every append, and the copies used several gigabytes before Android killed the app.
* `dictionaryWithObjectsAndKeys:` with nil as the first object gives an empty dictionary, and `+[NSMutableDictionary dictionaryWithObject:forKey:]` gives a mutable one.
* `-[NSUserDefaults setObject:forKey:]` with nil removes the value, and key-value coding passes nil to an object setter.
* `initWithDictionary:copyItems:`, `allValues`, `+[NSCharacterSet decimalDigitCharacterSet]`, `-[NSCalendar dateByAddingComponents:toDate:options:]`, `-[NSLocale displayNameForKey:value:]` (nil), and locale identifiers with a country and variants (`en_US_POSIX`).
* `NSURL`: `scheme`, `host`, `port`, `query`, `fragment`, `user`, `password`, `resourceSpecifier`, `lastPathComponent` and `pathExtension`.
* `CFNumber` handles 64-bit integers, doubles, and the `long`, `CFIndex`, `NSInteger` and `CGFloat` types. `CFStringGetFastestEncoding` answers UTF-8.
* `UIImage` initialisers return nil for missing or undecodable data.
* `NSURLConnection` with a request gives a connection that never finishes, as on a device that cannot reach the server, instead of nil.

Found through 20.0.0:

* The window's `rootViewController` (iOS 4), and a navigation controller that shows its top controller's current view when it appears. 20.0.0 replaces its root controller's view with the OpenGL view after pushing it, and the screen stayed black.
* Apps built for ARMv7 see the GPU of an iPhone 3GS (PowerVR SGX 535), which can use textures whose sizes are not powers of two. cocos2d refuses such PVR textures on the iPhone 3G's GPU that touchHLE reports otherwise, and the 20.0.0 atlases are such textures.
* `uname` writes its result; it filled a copy and left the caller's buffer as it was.
* Core Graphics: clipping to a mask and to any rectangle, linear and radial gradients, `kCGBlendModePlusLighter`, the text drawing mode (text is not filled in the stroke-only and invisible modes), bitmap images from grayscale, alpha-only and padded contexts, `CGColor` components, alpha and copies, and rendering hints. Transparency layers are accepted and draw nothing; paths, strokes and shadows are listed under Geometry and rendering.
* Literal syntax (`dictionaryWithObjects:forKeys:count:`), `NSDecimalNumber` (stored as an integer or a double), a memory-only `NSOutputStream`, `initWithArray:copyItems:`, `removeObjectsForKeys:`, `initWithBytesNoCopy:length:encoding:freeWhenDone:`, `dateByAddingTimeInterval:`, `fontWithSize:`, `interfaceOrientation`, `URLByAppendingPathComponent:`, `CFNumberGetType`, `CFStringAppendCharacters`, and more date format fields (`S`, `E`, `MMM`, `h`, `a`, `Z`).
* `dictionaryWithDictionary:` with nil gives an empty dictionary, and CommonCrypto accepts empty input given as a null pointer.
* Messages to blocks reach the block classes; the check that sends `+initialize` assumed every receiver was a known object.

Found through 21.0.4:

* Ivar offsets: when a class's ivars must move because its superclass is larger than the class was compiled against (common with private ivars under ARC), touchHLE now updates the offset variables the app's code reads. It used to change only its own copy of their address, so the app wrote into its superclass's ivars.
* Weak references (`objc_initWeak`, `objc_storeWeak`, `objc_loadWeakRetained` and the rest), which become nil when the object is deallocated, and associated objects.
* Method introspection and swizzling: `class_getInstanceMethod`, `class_getClassMethod`, `method_exchangeImplementations`, `method_getImplementation`, `method_setImplementation`, `class_addMethod`, `class_respondsToSelector`.
* Grand Central Dispatch: timer sources and semaphores. A semaphore wait on the main thread first runs the work waiting there.
* Key-value observing: observers hear of changes announced with `willChangeValueForKey:` and `didChangeValueForKey:`, of synthesized object properties being set, and, since stage 12, of the app's own `setKey:` setters being called (see below).
* `objc_msgSendSuper2_stret`, `objc_autoreleasePoolPush` and `Pop`, `sel_getUid`, subscripting of arrays and dictionaries, `createDirectoryAtURL:…`, `CGRectIsEmpty`, `CGRectContainsRect`, and the constants 21.0.4 links against from Accounts, Social, Address Book, Core Text, Core Media, Mobile Core Services, AVFoundation, UIKit and Foundation.
* Apps that link libc++ get the unwinder from the bundled libgcc_s, as iOS 5's libSystem provided it.
* `performSelector:withObject:afterDelay:` with a selector that takes no argument ignores the object, as on iOS.

Found in stage 12:

* Premultiplied bitmap contexts keep each color component at most as large as its alpha. Gamma encoding could store a nearly opaque white as 255 with alpha 254; 20.0.0 and 21.0.4 divide by alpha in 8 bits when they turn text into a texture, and the result wrapped around to black. This was the "font fault" of the store, the buttons and the large score digits (the thin dark lines left open in stage 11).
* Message forwarding: a class that implements `forwardInvocation:` receives a message it does not implement as an `NSInvocation` holding the arguments as sent, and `invokeWithTarget:` sends it on and returns the result. 20.0.0 and 21.0.4 wrap touches this way in their scrolling lists, which stopped touchHLE at the first touch on a store item.
* Key-value observing watches the app's own setters: observing a key wraps the app's `setKey:` in the class that implements it, as iOS does. 20.0.0 and 21.0.4 build their store lists from notifications about a node's `position`; without them a list stayed at its first four items.
* `CGRectIntersectsRect` takes rectangles with negative sizes by their edges. `NSClassFromString(@"SecureUDID")` is nil.
* Store unlocks: `--original-store` and the hook that sells hidden or paid characters and worlds for points ([unlocks.md](unlocks.md)).
* `--borrow-store-art` copies the pictures of downloadable characters and worlds from another build in the library whose catalog names the same download ([unlocks.md](unlocks.md)).
* The Wi-Fi interface `en0` exists, with a made-up, locally administered hardware address, which `if_nametoindex` and the routing `sysctl` (`NET_RT_IFLIST`) report. OpenFeint stores the address with every purchase and stopped touchHLE on 20.0.0's first one without it. AdColony then needed `CFStringLowercase`, and `CFStringCreateMutable` with a length limit.

