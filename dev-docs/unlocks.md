# What can be unlocked in Mega Jump today

Mega Jump sells characters, worlds, stages, power-ups and wallpapers. In touchHLE_MJ the game runs as on a device that is offline and has no App Store, so some of that cannot be had. This page says, per version, what a player can unlock by playing, what is out of reach, and what it would take to reach it. It is research only: nothing in touchHLE_MJ changes the game's economy.

## How the game pays for things

* **Coins** are picked up during a round. From 2.0.7 on, the Game Over screen turns them into **Mega Points**, the game's currency: in 12.0.0 a round with 115 coins gave 10 Mega Points, in 16.0.3 and later the score screen shows about one Mega Point for every ten coins. 2.0.7 gave nothing for 20 coins, so its rate is lower or has a threshold.
* **Mega Point packs** are App Store purchases for real money. touchHLE has no App Store: the purchase fails as on a device that cannot reach it.
* **Free Mega Points** came from offer walls and advertising (Tapjoy, Kiip, AdColony, Flurry), from entering a friend's "Mega Code" (2.0.7 and 12.0.0, checked on `megajump.net`), and in 17.0.4 from liking the game on Facebook. All of these need servers that are gone or SDKs that touchHLE replaces with fakes, so none of them pays out.

## Per version

| Version | Bought with Mega Points (reachable by playing) | Out of reach |
|---|---|---|
| 2.0 | Nothing is for sale. Redford is the only character. | — |
| 2.0.2 | Nothing: there are no Mega Points yet. Bluto is free and unlocks at once (checked in play). | Rosie, Buster and Foxworthy are App Store purchases ("BUY"). |
| 2.0.7 | The Extras: 10 characters besides Redford, stages 2 to 10, five power-ups and 14 wallpapers. The game's own text says Mega Points unlock them. | Mega Point packs; Mega Code rewards. |
| 12.0.0 | The store: 15 characters besides Redford, stages 2 to 20, the power-ups in their regular, super, turbo and mega grades, and wallpapers. | Mega Point packs; "Earn free MP" offers; Mega Code rewards. |
| 16.0.2, 16.0.3 | Everything in the store: 28 characters (1,500 each), 2 worlds, 40 stages, 32 power-ups, 10 pocket power-ups, 19 wallpapers. | Mega Point packs; "FREE MP!" offers. |
| 17.0.4 | 29 characters, 4 worlds, 79 stages, power-ups, pocket power-ups, save-star impulses, 19 wallpapers. | Mega Point packs; "FREE MP!" offers; the Facebook "like" reward; 18 characters that the bundled catalog hides (seasonal and promotional ones: Frankenford, Santa Redford, Jack O' Rabbit and the rest). |
| 20.0.0 | 17 characters, the world Prima, 80 stages, power-ups. | As 17.0.4, and 33 hidden characters and three hidden worlds (Magica, Eterna, Aeria). |
| 21.0.4 | 21 characters, 4 worlds, 80 stages, power-ups. | As 17.0.4, and 29 hidden characters. |

The counts for 16.0.x to 21.0.4 come from the store catalog that each build carries (`ofx_offline_config.zip`, read by OpenFeint's store add-on); the ones for 2.0.7 and 12.0.0 from the product identifiers in the game. In the catalogs, everything that is shown is priced in Mega Points; only the Mega Point packs are App Store products.

How long it takes: a character at 1,500 Mega Points is about 15,000 coins, which is around 130 rounds at the hundred-odd coins of an ordinary round. The stages sold in 16.0.x and later cost from 1,500 to more than 12,000 Mega Points each; buying all of them is several hundred thousand. That the stages also open by playing was not checked.

## What it would take to reach the rest

None of this is done: each changes the game's economy, and waits for the user's decision. Since December 2026 purchases fail as on a device that cannot reach the App Store, and the offer wall says that its service has closed, so nothing is left hanging.

* **App Store purchases (2.0.2's characters, Mega Point packs in every version).** touchHLE could answer StoreKit purchases with a successful transaction instead of a failure, behind an option, as a test store would. That gives everything for free and is a change to the game's economy, so it is the user's decision.
* **Hidden characters and worlds (17.0.4 to 21.0.4).** They are in the bundled catalog with `"visible": "0"`, and the live store showed them in season. touchHLE could set them visible when the catalog is loaded. 17.0.4 and later check the catalog against a SHA-1 checksum over a salt from the game, so a changed catalog file would need a new checksum; changing the parsed catalog in memory avoids that. Their pictures are in the bundle (21.0.4 keeps them under `dlc/payloads`), so they should display, but that was not tried.
* **Offer walls and advertising rewards.** Nothing to call: the networks are gone. touchHLE could grant a fixed reward when the button is pressed, which again is an economy change.
* **Mega Codes.** They were checked on `megajump.net`. The score server could answer them, but the game expects the old server's address and reply format, which are not documented.
