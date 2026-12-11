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

Only 21.0.4 carries the pictures of its hidden characters (`dlc/payloads`), so it is the build where they appear: all 29. In 17.0.4 and 20.0.0 the pictures of hidden characters and worlds were downloads from the game's server, which is gone; those stay hidden, because they could not be shown or played. The same goes for some visible ones (Rolf, Slartie, Magica and others in 16.0.x to 20.0.0): they are listed but cannot be used.

Checked on a Galaxy S22, with points earned in a recorded round and, because a character costs far more than one round earns, topped up through the game's own save for the test:

* 2.0.2: Rosie bought for 15,000 coins (the bank went from 15,013 to 13), still unlocked after a restart; Buster refused with "Not enough coins".
* 21.0.4: Razzle and Santa Redford, both hidden by the catalog, bought and still owned after a restart; Santa Redford cost 1,500 Mega Points (6,001 to 4,501, kept after the restart) and played a round.

## Pricing rule

* An item that cost real money gets the price later versions of the game charge for the same item in Mega Points, converted to the version's own currency at the game's rate. 2.0.2 has no Mega Points; 2.0.7 and later sell Rosie, Buster and Foxworthy for 1,500 Mega Points, and the game pays one Mega Point for ten coins, so they cost 15,000 coins from 2.0.2's coin bank.
* A hidden item keeps the price its catalog gives it. One without a price (21.0.4's "2nd Anniversary Redford", once a gift) gets the price most of the other characters in the catalog have: 1,500 Mega Points.

How long that takes: at a hundred-odd coins a round, a 1,500 Mega Point character is around 130 rounds, and a 2.0.2 character the same.

## Not changed

Mega Point packs, free Mega Points, offers, advertising rewards, Mega Codes, stages, power-ups and wallpapers stay as they are: packs fail as on a device without the App Store, offers say their service has closed, and the rest is bought with points as before.

## What it would take to reach the rest

* **Characters and worlds whose pictures were a download (16.0.x to 20.0.0).** The pictures are not in those apps. 21.0.4 carries the same characters' pictures, and for 20.0.0 the download addresses name the same files; touchHLE could put them where the older build keeps downloads, when a 21.0.4 app is in the library. Not done: it borrows files from another app.
* **Offer walls and advertising rewards.** Nothing to call: the networks are gone. touchHLE could grant a fixed reward when the button is pressed, which changes the economy.
* **Mega Codes.** They were checked on `megajump.net`. The score server could answer them, but the game expects the old server's address and reply format, which are not documented.
