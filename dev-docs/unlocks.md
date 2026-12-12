# Unlocking characters and worlds

Mega Jump sells characters, worlds, stages, power-ups and wallpapers. Some of them cost real money, and some are in the game but hidden by its store catalog. Since December 2026 (roadmap stage 12), touchHLE_MJ sells those characters and worlds for the game's own points, so that they can be had by playing. Everything else in the economy stays as the game shipped it.

[unlockables.md](unlockables.md) lists every unlockable thing in each version, with its price and how it can be had now.

## How the game pays for things

* **Coins** are picked up during a round. 2.0.2 keeps them in a coin bank that it never spends. From 2.0.7 on, the Game Over screen turns them into **Mega Points**: in 12.0.0 a round with 115 coins gave 10 Mega Points, and in 16.0.3 and later the score screen shows about one Mega Point for every ten coins.
* **Mega Point packs** are App Store purchases for real money. touchHLE has no App Store: the purchase fails as on a device that cannot reach it.
* **Free Mega Points** came from offer walls and advertising (Tapjoy, Kiip, AdColony, Flurry), from a friend's "Mega Code" (2.0.7 and 12.0.0, checked on `megajump.net`), and in 17.0.4 from liking the game on Facebook. Their servers are gone, so none of them pays out.

## What touchHLE_MJ changes

The option `--original-store` turns all of this off; on Android it is the check box "Sell locked characters and worlds for points" in each game's Options, which is ticked unless turned off.

* **2.0.2's paid characters.** Rosie, Buster and Foxworthy were App Store purchases. Their BUY button now asks "Buy Rosie?" and charges 15,000 coins from the coin bank; with fewer coins it says how many the bank holds. The game then unlocks the character as after a purchase, and keeps it.
* **Hidden characters and worlds (17.0.4 to 21.0.4).** The bundled catalog marks them `"visible": "0"`. When the game asks the catalog for its characters or worlds, touchHLE shows the hidden ones whose pictures are in the app, at their catalog price. The catalog itself, and its checksum, are left alone.

Only 21.0.4 carries the pictures of its hidden characters (`dlc/payloads`), so it is the build where they appear without help: all 29. In 16.0.x to 20.0.0 the pictures of many characters and worlds, hidden or not, were downloads from the game's server, which is gone. Hidden ones whose pictures are missing stay hidden, because they could not be shown or played; visible ones (Rolf, Slartie, Magica and others) are listed but cannot be used. [unlockables.md](unlockables.md) marks them "Pictures missing".

* **Pictures from 21.0.4 (`--borrow-store-art`, opt-in).** The option, the check box "Use another build's pictures for downloadable items" on Android, looks in `touchHLE_apps` for other builds of the game that carry the pictures in their bundle. The catalog names every download by an address that ends in its checksum; where the running build's catalog and the other build's name the same address for the same item, the files are the same, and touchHLE copies them into the running build's own download folder (`Library/Caches/openfeint/dlc`) and records the address in the game's download cache, as if the download had finished. Nothing is downloaded and the other build is only read. It works for 20.0.0 with 21.0.4 in the library: 36 of 20.0.0's 37 downloads match (about 60 MB), and with them 32 hidden characters, the worlds Magica, Eterna and Aeria, and the visible Rolf, Slartie and the rest become usable. Pirate Sheldon's download differs and stays hidden. 16.0.x and 17.0.4 downloaded older files (none, and one of 34, match), so they are not helped.

Checked on a Galaxy S22, with points earned in a recorded round and, because a character costs far more than one round earns, topped up through the game's own save for the test:

* 2.0.2: Rosie bought for 15,000 coins (the bank went from 15,013 to 13), still unlocked after a restart; Buster refused with "Not enough coins".
* 21.0.4: Razzle and Santa Redford, both hidden by the catalog, bought and still owned after a restart; Santa Redford cost 1,500 Mega Points (6,001 to 4,501, kept after the restart) and played a round.
* 20.0.0 with `--borrow-store-art` and 21.0.4 in the library: 70 downloads copied at start-up, 35 hidden characters and worlds offered with their pictures; Redford P.I. bought for 1,500 Mega Points (1,511 to 11), still owned after a restart, and played a round with its borrowed sprite.
* In both 20.0.0 and 21.0.4, Razzle first unlocked without taking any points. In each, it was the item whose earlier purchase had stopped touchHLE halfway (the faults fixed in this stage), and the game finished that purchase on the next attempt without charging. Bought on a clean 21.0.4 save, Razzle cost 1,500 Mega Points like any other (1,501 to 1).

## Pricing rule

* An item that cost real money gets the price later versions of the game charge for the same item in Mega Points, converted to the version's own currency at the game's rate. 2.0.2 has no Mega Points; 2.0.7 and later sell Rosie, Buster and Foxworthy for 1,500 Mega Points, and the game pays one Mega Point for ten coins, so they cost 15,000 coins from 2.0.2's coin bank.
* A hidden item keeps the price its catalog gives it. One without a price (21.0.4's "2nd Anniversary Redford", once a gift) gets the price most of the other characters in the catalog have: 1,500 Mega Points.

How long that takes: at a hundred-odd coins a round, a 1,500 Mega Point character is around 130 rounds, and a 2.0.2 character the same.

## Not changed

Mega Point packs, free Mega Points, offers, advertising rewards, Mega Codes, stages, power-ups and wallpapers stay as they are: packs fail as on a device without the App Store, offers say their service has closed, and the rest is bought with points as before.

## What it would take to reach the rest

* **Characters and worlds whose pictures were a download, in 16.0.x and 17.0.4.** No build at hand carries the files these versions downloaded. 21.0.4 carries newer versions of most of them, but whether those fit the older builds' code was not checked, so `--borrow-store-art` does not use them.
* **Offer walls and advertising rewards.** Nothing to call: the networks are gone. touchHLE could grant a fixed reward when the button is pressed, which changes the economy.
* **Mega Codes.** They were checked on `megajump.net`. The score server could answer them, but the game expects the old server's address and reply format, which are not documented.
