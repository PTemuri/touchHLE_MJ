# Contributing

touchHLE_MJ is a fork of [touchHLE](https://github.com/touchHLE/touchHLE) that exists to run Mega Jump. Please also read the [code of conduct](CODE_OF_CONDUCT.md).

## Where a contribution belongs

Almost everything belongs in touchHLE itself:

- anything that improves the emulator in general,
- support for any app other than Mega Jump,
- bugs you can also reproduce with an official touchHLE build.

For those, follow [touchHLE's contribution guide](https://github.com/touchHLE/touchHLE/blob/trunk/CONTRIBUTING.md) and use [its issue tracker](https://github.com/touchHLE/touchHLE/issues). touchHLE has its own rules about who may contribute and how changes are reviewed; they are described there and are not repeated here.

This repository takes only what is specific to Mega Jump and cannot go to touchHLE.

The changes made in this fork have not been through touchHLE's review and do not meet its contribution rules. Please do not submit them to touchHLE or copy them into a contribution there.

## Issues

Open an issue here when a Mega Jump build listed in the [status table](README.md#status) behaves differently from what the table says, or when a build listed as Playable crashes or misbehaves.

The issue form asks for the game version, the build of this fork, the device, and the log file. On Android the log is `touchHLE_log.txt` in the app's folder, which the "File manager" button in the app picker opens.

Do not attach or link to copies of the game.

## Pull requests

- Base your branch on `megajump-fixes`.
- Keep unrelated changes in separate commits.
- Run `dev-scripts/format.sh` and `dev-scripts/lint.sh` before pushing. [dev-docs/building.md](dev-docs/building.md) explains how to build.
- Say which Mega Jump versions you ran, on which device, and how far you got in each.
- If the change alters what a version can do, update the status table in [README.md](README.md) and [dev-docs/mega-jump.md](dev-docs/mega-jump.md) in the same pull request.

## Licence

The source code is under the Mozilla Public License 2.0, the same as touchHLE. By contributing you agree to release your changes under that licence.
