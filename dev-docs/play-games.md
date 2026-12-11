# Google Play Games

Could touchHLE_MJ use Google Play Games, for leaderboards or to fill in the player's name and picture so that the name need not be typed? Research from Google's documentation, December 2026. Nothing was registered or signed in to.

## What Play Games needs

* **A registered game.** Play Games Services work only for a game set up in the Play Console: a Play Games Services project, created inside a Google Cloud project, whose project ID goes into the app's manifest. ([Set up Google Play Games Services](https://developer.android.com/games/pgs/console/setup))
* **An OAuth credential tied to the app.** The credential names the app's package name and the SHA-1 fingerprint of the certificate that signs the build players run. A build signed with another key gets `SIGN_IN_REQUIRED` or `DEVELOPER_ERROR`. ([Setup](https://developer.android.com/games/pgs/console/setup), [Troubleshooting](https://developer.android.com/games/pgs/android/troubleshooting))
* **Published, or players listed as testers.** While a game is unpublished, only Google accounts added as testers (one by one, or through a Play Console test track) can sign in; everyone else gets OAuth and 404 errors. ([Enable accounts for testing](https://developer.android.com/games/pgs/test))
* **Google's client library.** Sign-in and the player's profile come from `com.google.android.gms:play-services-games-v2`. ([Migrate to v2](https://developer.android.com/games/pgs/android/migrate-to-v2)) The Play services libraries are not open source: they are distributed under Google's SDK terms, and F-Droid's maintainers treat them as non-free. ([Android SDK terms](https://developer.android.com/sdk/terms), [F-Droid forum](https://forum.f-droid.org/t/google-play-mobile-services/1433))

## What it would give

Once signed in, the player's display name and profile picture are available (`Player.getDisplayName()`, `getIconImageUri()`, `getHiResImageUri()`). ([Player](https://developers.google.com/android/reference/com/google/android/gms/games/Player)) Play Games also has its own leaderboards and achievements.

## Without registering

Nothing. Every Play Games call, including reading the player's name, goes through the registered project and credential; there is no anonymous or unregistered access. The general "Sign in with Google" through Android's Credential Manager would also give a name and picture, but it too needs an OAuth client in a Google Cloud project, checked against the package name and signing certificate. ([About Sign in with Google](https://developer.android.com/identity/sign-in/credential-manager-siwg), [Implementation](https://developer.android.com/identity/sign-in/credential-manager-siwg-implementation))

## What registering would mean here

* touchHLE_MJ would need a Play Console developer account and a game entry of its own, which it is not (it is an emulator, and the games it runs belong to others).
* Every build that signs in would have to be signed with the registered key. Builds that people make themselves from the source could not sign in.
* Until the app is published on Play, each player would have to be added as a tester by hand.
* The APK would contain a non-free Google library. touchHLE_MJ's binaries are distributed under the GPL 3 or later, and adding the proprietary library raises a licence question that would need a decision of its own.

## Recommendation

Do not integrate Play Games. Keep the score server for leaderboards, and keep the typed name: it is entered once in "Online" and applies to every game. The one way to fill in a name without registering anything is the device owner's profile, and Android gives an app that only with the contacts permission, which is more than a name is worth.
