# How the versions of Mega Jump differ

The major changes between the nine versions touchHLE_MJ has been tested with. The facts come from each app's `Info.plist`, its binary (the Objective-C classes it contains), its bundled files and store catalog, and from playing it on a Galaxy S22. What is inferred rather than seen is marked *(inferred)*. [unlockables.md](unlockables.md) has the full price lists.

## At a glance

| Version | Minimum iOS | Built with | Devices | Screen | Currency | Store |
|---|---|---|---|---|---|---|
| 2.0 | 3.0 | iOS 3.0 SDK, armv6 | iPhone | 320×480 | coins (score only) | none |
| 2.0.2 | 3.0 | iOS 3.0 SDK, armv6 | iPhone | 320×480 | coins, kept in a bank | 4 characters (3 App Store, 1 free) |
| 2.0.7 | 3.0 | iOS 4.0 SDK, armv6 | iPhone | 320×480 | Mega Points | Extras: characters, stages, power-ups, wallpapers |
| 12.0.0 | 3.0 | iOS 4.2 SDK, armv6 | iPhone | 320×480 | Mega Points | store with power-up grades |
| 16.0.2 | 3.0 | iOS 5.0 SDK, armv6 | iPhone | 320×480, Retina icon | Mega Points | catalog-driven store, worlds |
| 16.0.3 | 3.0 | iOS 5.1 SDK, armv6 | iPhone | as 16.0.2 | Mega Points | as 16.0.2 |
| 17.0.4 | 4.3 | iOS 6.0 SDK, armv7 | iPhone | 320×480 | Mega Points | 4 worlds, hidden seasonal characters |
| 20.0.0 | 4.3 | iOS 6.1 SDK, armv7 | iPhone and iPad | iPhone 5 (320×568), `-hd` art | Mega Points | new prices, 3 worlds hidden |
| 21.0.4 | 5.0 | iOS 8.3 SDK, armv7 | iPhone and iPad | iPhone 5, `-hd` art | Mega Points | all worlds shown, hidden characters' art bundled |

## Gameplay

* **2.0**: one character, Redford, one endless climb. Coins add to the score.
* **2.0.2**: a character choice under Extras (Redford, Bluto, Rosie, Buster, Foxworthy), each with its own sprite atlas. Coins also go into a saved coin bank that nothing spends *(inferred: nothing in the code reads it except to add to it)*.
* **2.0.7**: stages to choose from (10), power-ups bought before a round (Power Shield, Lucky Blast, Anti Gravity, Super Magnet, Save Star) and wallpapers. 11 characters.
* **12.0.0**: 20 stages, the first 11 opening as they are reached; seven power-ups in four grades (regular, turbo, super, mega); 16 characters.
* **16.0.2, 16.0.3**: worlds. The world Prima has ten stages and their Hardcore variants; Magica adds 20 more. Pocket power-ups, used during a round. 28 characters, all at 1,500 Mega Points. The Game Over screen shows a weekly rank. 16.0.3 adds two purchase dialogs and a video-advertising SDK to 16.0.2 *(from earlier testing)*.
* **17.0.4**: four worlds (Prima, Magica, Eterna, Aeria) and 79 stages; Save Star impulses; a weekly rank inviting a Game Center sign-in. 47 characters in the catalog, 18 of them hidden (seasonal and promotional ones the live store showed in season).
* **20.0.0**: a redesigned interface (new menus, score screen, the BanzaiBros and Fry fonts, outlined and shadowed text drawn by the game's own text-effect code), the iPhone 5's taller screen, high-resolution art. Characters get differentiated prices (500 to 5,000 Mega Points). Only Prima is offered; Magica, Eterna and Aeria are hidden, as are 33 characters. A "promo" row on the world screen advertises Get Set Games' other apps. SHARE on the score screen uses the activity sheet.
* **21.0.4**: the 20.0.0 design, with all four worlds offered again and the pictures of every downloadable character and world bundled in the app (`dlc/payloads`), so nothing needs the network. 29 characters stay hidden by the catalog. Advertising placements (pause, stage clear, foreground, "Game Over free MP", "Save me") are configured in the catalog. A main-menu promotion for Mega Jump 2.

## Currencies and store

* **2.0**: none.
* **2.0.2**: three characters sold on the App Store; Bluto free.
* **2.0.7**: Mega Points, earned by turning coins in at Game Over, buy everything under Extras; Mega Point packs on the App Store; Mega Codes give points for referring friends.
* **12.0.0**: as 2.0.7, plus Tapjoy's "Earn free MP" offers.
* **16.0.x**: the store becomes data: OpenFeint's store add-on (`OFXStore`) reads a catalog (`ofx_offline_config.zip`) of characters, worlds, stages, power-ups, pocket power-ups and wallpapers. The live catalog could add items; the pictures of newer ones were downloaded on demand. Free Mega Points from Tapjoy, Kiip and AdColony.
* **17.0.4**: the catalog gains a "visible" flag per item, a checksum, Save Star impulses and a Facebook "like" reward of 500 Mega Points.
* **20.0.0**: prices per character; promotions in the catalog.
* **21.0.4**: advertising configuration in the catalog; downloadable content bundled.

## Online services and SDKs

Counted from the classes each binary contains.

| Version | Leaderboards and achievements | Advertising and offers | Analytics and crash reports | Social |
|---|---|---|---|---|
| 2.0, 2.0.2 | OpenFeint | MoPub | Google Analytics | Facebook, Twitter (through OpenFeint) |
| 2.0.7 | OpenFeint | MoPub, PlayHaven | Google Analytics | Facebook, Twitter |
| 12.0.0 | OpenFeint | MoPub, Tapjoy | Google Analytics | Facebook, Twitter |
| 16.0.2, 16.0.3 | OpenFeint (with Game Center behind it) | MoPub, Tapjoy, Kiip, AdColony | Flurry, Google Analytics | Facebook (Get Set Games' wrapper), Twitter (ShareKit), email |
| 17.0.4 | OpenFeint, Game Center | Tapjoy, Kiip, Chartboost, Vungle | Flurry, Google Analytics, Crittercism | Facebook (Get Set Games' wrapper), Twitter, email |
| 20.0.0 | OpenFeint, Game Center | Tapjoy, Kiip, Chartboost, Vungle, Mobclix | Flurry, Google Analytics, Crittercism | activity sheet |
| 21.0.4 | OpenFeint, Game Center | Fuse, AppLovin, Chartboost, Unity Ads, Vungle, Kiip, AdColony, AdMob | Flurry, Google Analytics, Crashlytics | Facebook SDK, activity sheet |

All of these are gone or replaced by fakes in touchHLE_MJ; leaderboards and achievements work against the score server of [online.md](online.md). The game's own server, `megajump.net`, served news, Mega Codes and (from 17.0.4) downloadable pictures *(inferred from the addresses in the catalog and binary)*.

## Minimum iOS and screens

* iOS 3.0 up to 16.0.3, iOS 4.3 for 17.0.4 and 20.0.0, iOS 5.0 for 21.0.4. The first three versions were built for armv6 alone, as were 12.0.0 and 16.0.x; 17.0.4 and later for armv7.
* Up to 17.0.4 the game is iPhone-only at 320×480 points. 16.0.x ship a Retina icon but no Retina art; 17.0.4 declares portrait only.
* 20.0.0 and 21.0.4 are universal (iPhone and iPad), have an iPhone 5 launch image and high-resolution `-hd` art. As an iPad they lay out the menu at iPhone size in a corner *(seen in touchHLE; how a real iPad showed them is not known)*.
* 21.0.4's bundle version is 1.0.6, with 21.0.4 as its short version string; it is about 100 MB unpacked, three to five times the size of the others, because of the bundled pictures.
