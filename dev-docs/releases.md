# Releases

GitHub Actions builds touchHLE_MJ for Android, Windows and macOS when a tag is pushed (`.github/workflows/touchHLE_release.yml`). Only the Android build is published.

| Tag | What it makes |
| --- | --- |
| `stage-N` | A pre-release, at the end of a roadmap stage. Its notes say which commit it was built from. |
| `v<touchHLE version>-mj<N>`, for example `v0.3.0-mj1` | A release, marked as the latest one. |

## Version numbers

The version is what `git describe --tags --match 'v[0-9]*'` says, so only release tags count: touchHLE's own (`v0.3.0`) and this fork's (`v0.3.0-mj1`). A build from a release tag is called after it; a later build is called `v0.3.0-mj1-4-gabc1234` (four commits later, at commit `abc1234`); before the first release builds are counted from touchHLE's `v0.3.0`. Every name starts with the touchHLE release the fork is based on. The `stage-N` tags never become the version.

`<N>` counts this fork's releases and keeps counting when the touchHLE base changes: after `v0.3.0-mj2` might come `v0.4.0-mj3`.

The version appears in the APK's file name (`touchHLE_MJ_v0.3.0-mj1_Android_AArch64.apk`), at the bottom of the app's library screen and in its About dialog, in the first lines of `touchHLE_log.txt`, and from `touchHLE --version` on a computer.

Android's `versionCode` is the number of commits up to the one built, so each build made later from this branch has a higher one and installs over the earlier ones. It is counted in GitHub Actions' full clone; a shallow clone counts fewer commits, so a local build from one cannot be installed over a release.

## Making a release

1. Write `release-notes/<tag>.md`: what the release is, how to install it, which Mega Jump versions work and how far, how to add a game, the score server, and the known gaps. No game files, and no links to places to get them. The workflow adds `release-notes/licences.md` at the end.
2. Commit it and push the branch.
3. Tag the commit and push the tag, for example:

   ```
   git tag -a v0.3.0-mj1 -m "touchHLE_MJ v0.3.0-mj1" && git push fork v0.3.0-mj1
   ```

The Android job then checks that the build's version is the tag's name, that the notes file exists and that the build is signed with the repository's key, and publishes the release with the APK, `LICENSE-MPL-2.0.txt` and `COPYING-GPL-3.0.txt`. If any check fails, nothing is published; fix the cause, delete the tag on GitHub and push it again.

## Signing

Both releases and pre-releases are signed with the key in the repository's secrets (`ANDROID_KEYSTORE_BASE64` and the passwords), so each installs over the one before without losing the games and saves. A pre-release built without the secrets is signed with a temporary key and says so in its notes; a release is not made without them.

## Licences

The source code is under the Mozilla Public License 2.0 and the released app under the GNU General Public License, version 3 or later. Both texts are attached to each release and are in the app, under "About and licences" → "Licences" at the bottom of the library, together with the notices of every library and font the app contains.
