# Playing across two devices

Mega Jump can use a second device in two ways. "Use as remote" and "Use as display" let one device show the game while another steers it. A two-player mode pits two players against each other. This page says how the game does both, what touchHLE_MJ supports, how it was checked, and where an internet service for matches could run. Findings marked *(inferred)* come from reading the game's code rather than from watching it.

## What the game does

### Remote control ("Use as remote", "Use as display")

* **Where it is.** 12.0.0, 16.0.2, 16.0.3 and 17.0.4: the pink screen button in the settings bar (and in 16.0.x and 17.0.4 the pause menu) opens the remote setup, with "Use as remote" and "Use as display". 20.0.0 and 21.0.4 still contain all of the code (`RemoteControl` and its screens are the same as 16.0.3's), but their redesigned settings screen has no button for it, so it cannot be reached. 2.0.x has none of it.
* **Pairing.** Both sides create a `GKSession` with the session ID `com.getsetgames.megajump.remote` and no display name. The display uses client mode (it looks for remotes), the remote uses server mode (it advertises itself). When the display sees a remote (`GKPeerStateAvailable`) it connects at once; the remote accepts every request without asking. Only one remote and one display take part.
* **Packets.** All data goes through Get Set Games' `GSGNetwork`, to the connected peer with `sendData:toPeers:withDataMode:error:`. Each packet is an 8-byte header, a running packet counter and a packet ID (both 32-bit, little-endian), followed by up to 1,008 bytes of data. Reliable packets are sent reliably, frequent ones (tilt, player state) unreliably.
* **What is exchanged.** The display runs the game and tells the remote which screen to show; the remote sends what the player does.

| ID (16.0.x, 17.0.4) | From | Meaning |
|---|---|---|
| 1 | remote | tilt (a 32-bit float) |
| 2 to 8 | display | show main menu, stage select, game, game playing, game over, pause, waiting |
| 9 to 19 | remote | Play, stage left and right, world left and right, play stage, Save Star, pause, restart, stages, resume |
| 20 to 23 | remote | music and sounds off and on |
| 24 | display | game start |
| 25 | display | Save Star count |
| 26 to 30 | display | stage select shown, stage and world moved |
| 31 | display | player ID (the character's identifier and its sprite details) |
| 32 | display | player state: position, flip, rotation and scale, many times a second |
| 33 | remote | tap |

* **Versions.** 16.0.2, 16.0.3 and 17.0.4 use the same packet IDs (17.0.4 was checked against 16.0.3's in play, and 20.0.0 and 21.0.4 have the same code *(inferred)*). 12.0.0 differs: it has no worlds, so its IDs from 12 on are shifted. Seen in play, it sends the Save Star count as 23 and the player ID as 27, and 16.0.3's "play stage" (14) does nothing in it. **Both devices must run 12.0.0, or both 16.0.x or 17.0.4.** Nothing in the packets names the version, so a mismatched pair connects and then misbehaves.

### Two-player mode

* The class `Multiplayer` (12.0.0 to 21.0.4) pairs two players either nearby, with `GKPeerPickerController` and a `GKSession` named `MEGAJUMP`, or over the internet with `GKMatchmakerViewController` and `GKMatch`. It exchanges a random seed, the chosen stage, readiness and each player's position and direction, with packet IDs 1 to 8 of its own.
* **No version can reach it.** 12.0.0 has a handler that logs "/app/MainMenu/Multiplayer/" but no button for it, 16.0.x and 17.0.4 have `-[MainMenuLayer menuMultiplayer:]` but no menu item refers to it, and 20.0.0 and 21.0.4 dropped the handler. The game's own menus therefore offer only the remote control. *(Inferred from the code, and from the main menus of 12.0.0, 16.0.3 and 17.0.4, which show no such entry.)*

## What touchHLE_MJ does

`GKSession` finds other copies of touchHLE on the same local network and connects to them over ordinary sockets, in place of Bluetooth and Bonjour. Nothing is started until the game opens a session, which happens only when the player chooses "Use as remote" or "Use as display". The session stays on the local network, apart from hosts the player names with `--nearby-peer=`.

* **Discovery (UDP, port 47621).** A session that advertises itself (server or peer mode) broadcasts `touchHLE-GK 1 ANNOUNCE session peer-id mode tcp-port name` (tab-separated) once a second and answers probes with the same line. A session that looks for others (client or peer mode) broadcasts `touchHLE-GK 1 PROBE session` once a second. A peer not heard from for four seconds becomes unavailable. On Android, touchHLE holds a Wi-Fi multicast lock while a session exists, because some phones drop broadcasts without one.
* **Connection (TCP).** The connecting side sends `touchHLE-GK 1 HELLO session peer-id name` and a newline. The other side's app then accepts (`touchHLE-GK 1 ACCEPT`) or declines (`DENY`). After that, every message the game sends is one frame: a 32-bit big-endian length and the bytes. Reliable and unreliable data both go over the connection, which is fine on a local network. Closing the connection disconnects the peer.
* **`--nearby-peer=HOST`** (repeatable, or comma-separated) also probes and announces to that host directly. It is for networks where broadcasts do not arrive, such as an emulator behind its NAT reaching a phone.
* `GKPeerPickerController` and `GKMatch` are not implemented, because nothing reachable uses them. `GKMatchmakerViewController` still says matches over the internet are not available.

## How it was checked

On a Galaxy S22 and the Mac on the same Wi-Fi network (192.168.4.0/22), with `dev-scripts/nearby-peer.py` standing in for the second device. The script speaks touchHLE's discovery and framing and the game's packets, written from the description above.

* **Phone as display, Mac as remote:** 16.0.3 and 17.0.4 found the Mac, connected, and sent their menu, Save Star count and player ID. The Mac's Play, play stage and tap packets took the phone to stage select, started the first stage ("GO!"), and its tilt packets steered the round while the phone sent player state about 30 times a second. 12.0.0 connected and moved to stage select, then ignored 16.0.3's "play stage", which showed the version difference.
* **Phone as remote, Mac as display:** 16.0.3 advertised itself, accepted the Mac's connection, showed "Remote mode" with Play on the Mac's "show main menu" packet, and its Play button reached the Mac as packet 9.
* **Not exercised:** two real copies of touchHLE against each other. Only one phone is attached. The Android 17 emulator cannot draw the game, and the other emulator image on this Mac stays locked and returns black screens with host graphics, so neither could stand in. Two phones, or a phone and a tablet, on one network are needed; the protocol on both sides is the same code that the test script was written against. The two-player mode, being unreachable, was not exercised at all.

## Matches over the internet

The score server answers one request at a time and keeps no connection open, so it cannot relay a running game as it stands. A relay has to hold two connections and pass about 30 small messages a second each way for the length of a round.

| Option | What it costs | Limits, and what happens at them | Latency | Work to run | Players host it? |
|---|---|---|---|---|---|
| Cloudflare Durable Objects (the score server's present host), one object per match holding both WebSockets | Free plan: 100,000 requests and 13,000 GB-s a day. Paid: $5 a month minimum, including 1 million requests and 400,000 GB-s, then $0.15 per million requests and $12.50 per million GB-s. Incoming WebSocket messages count 20 to 1, outgoing ones are free. [1][2] | On the free plan, operations fail with an error once a daily limit is reached, until 00:00 UTC. [1] Up to 32,768 WebSockets per object. [3] | The object stays where its first request came from; good if both players are near each other, worse across continents. [4] | Small: the Worker the project already has plus one class; no server to maintain. | Anyone can deploy it to their own free account, as with the score server. |
| Small always-on server: Fly.io | $2.19 a month for a shared-cpu-1x with 256 MB, billed by the second; a $5 monthly allowance once a card is added. [5] | A fixed machine: no per-message limit, but one machine for everyone; it can be started in a chosen region. | One region, chosen. | A container and a process to keep running and updating. | Yes, with their own account. |
| Small always-on server: a VPS (Hetzner CX23) | From €5.99 a month excluding VAT, 20 TB traffic included (Hetzner raised prices in 2026; check the live page). [6] | As above. | One region (Germany or Finland). | An operating system, updates and a process to maintain. | Yes. |
| Hosted realtime service: Ably | Free: 200 concurrent connections, about 6 million messages a month, 500 messages a second; paid from about $29 a month. [7] | Free-plan limits refuse beyond them. Ably's figures are from its own comparison pages. | Global edge network. | Little, but the game's data must be wrapped in Ably's protocol and a key handed to every copy of touchHLE. | No; one account's key is shared. |
| Players host it themselves | Nothing | Depends on their network: the host must accept incoming connections (port forwarding), which many home and mobile networks prevent. | Best when close. | A relay binary or the existing local mode with `--nearby-peer=` across a router. | That is the option. |

One round of remote play is about 3 minutes at about 60 messages a second in all, roughly 10,800 incoming messages. On Durable Objects that is about 540 billed requests and, if the object stays active, about 23 GB-s at 128 MB. So the free plan covers about 185 rounds a day, and the $5 plan about 1,850 rounds a month before overage.

**Recommendation: build no internet service now.** Nothing in the game that a player can reach uses one. The remote control uses `GKSession`, which on iOS too was for devices near each other. Internet play exists only in the two-player mode, which no version can open. If the user wants that mode, touchHLE would first have to make it reachable (for example with an option that opens the hidden `menuMultiplayer:` of 16.0.x and 17.0.4). The host should then be **Cloudflare Durable Objects on the project's existing account**: no new provider, free for a few hundred rounds a day, $5 a month beyond that, and anyone can deploy their own copy as with the score server. A small VPS or Fly.io machine (about $2 to $7 a month) is the fallback if one region's latency or the daily cut-off is a problem.

Sources, read in December 2026:
1. Cloudflare, Durable Objects pricing: https://developers.cloudflare.com/durable-objects/platform/pricing/
2. Cloudflare, Workers pricing: https://developers.cloudflare.com/workers/platform/pricing/
3. Cloudflare, Durable Objects limits and WebSockets: https://developers.cloudflare.com/durable-objects/platform/limits/ and https://developers.cloudflare.com/durable-objects/best-practices/websockets/
4. Cloudflare, Durable Objects data location: https://developers.cloudflare.com/durable-objects/reference/data-location/
5. Fly.io, pricing: https://fly.io/pricing/
6. Hetzner, cost-optimized cloud servers: https://www.hetzner.com/cloud/cost-optimized/
7. Ably's comparison pages, for example https://ably.com/compare/ably-vs-cloudflare-durable-objects
