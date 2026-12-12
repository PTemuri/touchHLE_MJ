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

* The class `Multiplayer` (12.0.0 to 21.0.4) is a two-player race: both players play the same stage and each sees the other as a second character. It was written for Apple's nearby peer picker (`GKPeerPickerController`, with a `GKSession` named `MEGAJUMP`) and started on Game Center matches (`GKMatchmakerViewController` and `GKMatch`), with packet IDs 1 to 8 of its own.
* **No version can reach it, and none can play it as shipped.** No menu item leads to it, no version links the peer picker, and the class never sends a packet. [The hidden two-player mode](#the-hidden-two-player-mode) below has the details, and how far touchHLE got by stepping in.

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

**Recommendation: build no internet service now.** Nothing in the game that a player can reach uses one. The remote control uses `GKSession`, which on iOS too was for devices near each other. Internet play exists only in the two-player mode, which no version can open. If the user wants that mode, touchHLE would first have to make it reachable and repair it ([How to unlock it](#how-to-unlock-it)). The host should then be **Cloudflare Durable Objects on the project's existing account**: no new provider, free for a few hundred rounds a day, $5 a month beyond that, and anyone can deploy their own copy as with the score server. A small VPS or Fly.io machine (about $2 to $7 a month) is the fallback if one region's latency or the daily cut-off is a problem.

Sources, read in December 2026:
1. Cloudflare, Durable Objects pricing: https://developers.cloudflare.com/durable-objects/platform/pricing/
2. Cloudflare, Workers pricing: https://developers.cloudflare.com/workers/platform/pricing/
3. Cloudflare, Durable Objects limits and WebSockets: https://developers.cloudflare.com/durable-objects/platform/limits/ and https://developers.cloudflare.com/durable-objects/best-practices/websockets/
4. Cloudflare, Durable Objects data location: https://developers.cloudflare.com/durable-objects/reference/data-location/
5. Fly.io, pricing: https://fly.io/pricing/
6. Hetzner, cost-optimized cloud servers: https://www.hetzner.com/cloud/cost-optimized/
7. Ably's comparison pages, for example https://ably.com/compare/ably-vs-cloudflare-durable-objects

## The hidden two-player mode

Researched in December 2026 to answer three questions: where the mode comes from, which version could support it, and how it could be opened. Every claim is from the game's code (disassembly of each version's binary), its files, the phone experiment below or the web search at the end. Claims marked *(inferred)* come from reading code that was not run, or from absence.

### Where it comes from

**The versions that have it.** 2.0, 2.0.2 and 2.0.7 have no trace of it. From 12.0.0 on, every version has a `Multiplayer` class built from `Classes/Scenes/Multiplayer.mm` (the source path is in the binary), next to `RemoteControl`. Both are subclasses of Get Set Games' `GSGNetwork`, so the mode arrived with update 12, the remote control and TV-out update. Versions between 2.0.7 and 12.0.0 are not in the collection, so it may have begun a little earlier.

| Version | Entry point | The game's hooks into `Multiplayer` |
|---|---|---|
| 12.0.0 | `-[MainMenuLayer menuMultiplayer:]` | Stage select, stage start (seed), start and restart (ready handshake), opponent added, position sent, coins "owned by" a player |
| 16.0.2, 16.0.3, 17.0.4 | `-[MainMenuLayer menuMultiplayer:]` | As 12.0.0, plus the world pages of the new stage select |
| 20.0.0 | none | Stage start (seed), opponent added, position sent, stage list. Start and restart no longer wait for the other player. |
| 21.0.4 | none | Stage start (seed) and stage list only. No opponent and no positions. |

`Multiplayer` itself is the same in all of them. It has the same 34 methods, the same instance variables (a random ID, a random seed, the game type, the match, the opponent and two ready flags) and the same handlers for packets 1 to 8 *(20.0.0 and 21.0.4 compared by method list and by the notifications their packet handler posts)*.

**What the code does** (read in detail in 16.0.3):

* **Entry.** `menuMultiplayer:` logs the analytics page `/app/MainMenu/Multiplayer/` and calls `newPeerMatchRequest:0`. That method stops cocos2d's drawing, resets the mode's state and returns. Nothing then shows the peer picker. `GKPeerPickerController` is not among the classes any version imports, so the line that created it is not in the build. The picker's delegate methods are present, though, and they show the intended flow.
* **Nearby (the picker's flow).** The picker would ask `peerPickerController:sessionForConnectionType:`, which creates a `GKSession` with the ID `MEGAJUMP`, no display name and peer mode. Once a peer is connected, `peerPickerController:didConnectPeer:toSession:` takes over the session and its data handler, restarts drawing, draws a random number below 1,000,000 and sends it as packet 1.
* **Over the internet.** If the player chose "online" in the picker and is signed in to Game Center (through OpenFeint), `newMatchRequest:` asks for a match of 2 to 4 players in a player group and shows `GKMatchmakerViewController`. When it finds a match, the game keeps the `GKMatch`, becomes its delegate and restarts drawing. **The path is unfinished.** `GSGNetwork` sends only through a `GKSession` (`sendData:toPeers:withDataMode:error:`), and no version refers to `GKMatch`'s send methods. The match's state-change and failure handlers are empty, and nothing sends the handshake. Received match data would reach the packet handler, but nothing could ever be sent back.
* **Packets** (`GSGNetwork`'s 8-byte header, as for the remote; IDs of its own):

| ID | Sent by | Meaning |
|---|---|---|
| 1 | both | Handshake: the random number. The higher number becomes the client, which follows; the lower becomes the server, which chooses. The server's number becomes the shared random seed. Both go to stage select. |
| 2, 3, 4 | server | Show stage *n*; stage left; stage right. The client's stage select follows. |
| 5 | server | Play the stage: both start the round. |
| 6 | both | The player's position (x, y) and direction, 12 bytes, unreliable, from every player update (about 120 a second on the phone). The other side moves its opponent there. |
| 7 | client | Ready: the client tapped Play. |
| 8 | server | Go: both start once both are ready. |

* **A round.** Both devices seed the stage generator with the shared seed instead of the clock (`-[Game initGame]`), so they get the same stage *(inferred: same layout)*. The opponent is a `PlayerMP` drawn with the first character's sprite (`player01_idle_0000.png`). One peer ID and one opponent are kept, so a round has two players, although the match request allows four. Nothing is exchanged at Game Over: there is no winner, no score comparison and no result screen. Each player sees the ordinary single-player Game Over. If the other player disconnects, the alert "Opponent Disconnected / The other player disconnected. Returning to main menu." returns to the main menu.
* **Assets.** Nothing of its own: no menu button, no art or sound, no nib or layout file, and no strings beyond that alert. File names and atlas plists of every version were searched for multi, versus, opponent, host, peer and similar. A `menuHost:` handler next to `menuMultiplayer:` only logs `/app/MainMenu/Host/`.
* **The bug that stops it.** `-[GSGNetwork sendNetworkPacketID:withData:ofLength:reliable:]` drops every packet unless `GSGNetwork`'s `isConnected` flag is set. `GSGNetwork init` clears it, and in 16.0.3 only `RemoteControl` sets it. Every access to that instance variable was listed: `RemoteControl` sets it when a peer connects or asks to connect, and `Multiplayer` never does. `Multiplayer` is a separate object, so even with the picker it could not send its handshake. The experiment confirmed this.

**What it is.** It is an unfinished feature, started for update 12 next to the remote control, never given a button, and later cut down step by step: 20.0.0 lost the menu handler and the ready handshake, and 21.0.4 also lost the opponent. Nothing outside the app turns it on:

* `menuMultiplayer:` exists only as a method name. No code refers to its selector, so no menu, URL handler or `performSelector:` can call it.
* No setting, default, catalog entry or server field mentions it.
* Device type plays no part.

Nothing in the files says it shipped. The web search found no review, news story or store text that mentions a two-player mode. The coverage of update 12 describes the remote control and TV-out only [8][9]. TouchArcade's "free MP has returned" in 2011 means Mega Points, earned by watching videos (the game's `/app/MainMenu/EarnFreeMP/` page) [10]. *(Inferred: it never shipped.)*

### Which version can support it

| Version | What a playable round lacks |
|---|---|
| 12.0.0 | The picker, the `isConnected` flag and a way in. Its stage select has no worlds. The experiment reached its stage select. |
| 16.0.2, 16.0.3, 17.0.4 | The same three. Otherwise complete: stage select for both sides, ready and go, the opponent and its movement. |
| 20.0.0 | The same, and its stage list stalls: with the mode connected, tapping a stage does nothing (tried on the phone; without the mode the same tap starts the stage). Start no longer waits for the other player. |
| 21.0.4 | As 20.0.0, and no opponent is drawn or sent. |

**The best candidate is 16.0.3** (16.0.2 and 17.0.4 have the same code). It is the newest version where all the round's pieces remain, and the only one that played a full round in the experiment. 12.0.0 has the same pieces and should work the same way *(inferred)*. 20.0.0 and 21.0.4 would need the game's stage list patched as well.

### How to unlock it

From least to most invasive:

1. **A setting, default or catalog value the game reads:** there is none.
2. **touchHLE calls the handler**, for example an option that does what `menuMultiplayer:` does at the main menu. On its own this freezes the menu: drawing stops, and no picker appears to start it again.
3. **touchHLE stands in for the peer picker.** It gets the session from `peerPickerController:sessionForConnectionType:`, makes it available, and connects to another copy of touchHLE with the local-network `GKSession` that already exists. It then hands over with `peerPickerController:didConnectPeer:toSession:`. This is enough to receive: the other side's handshake moves the game to stage select. The game still sends nothing.
4. **Also set `GSGNetwork`'s `isConnected` on the `Multiplayer` object at the hand-over.** This is the line the game is missing: touchHLE would be writing one byte of the game's state. With it, 16.0.3 plays a full round.
5. **Over the internet.** The game's own `GKMatch` path cannot send, so implementing `GKMatch` and `GKMatchmakerViewController` alone would not help: the game's send routine would also have to be redirected to the match. Simpler: keep the picker stand-in and carry the `MEGAJUMP` `GKSession` over a relay instead of the local network. Then no `GKMatch` is needed, and the relay is the one costed in [Matches over the internet](#matches-over-the-internet).
   * Load is higher than for the remote: each device sends its position about 120 times a second (measured below). A 3-minute round is therefore about 43,000 incoming messages, about 2,200 billed Durable Object requests.
   * That is about 45 rounds a day on the free plan and about 450 a month in the $5 plan before overage.

Steps 3 and 4 together are small (about a hundred lines in `gk_session.rs` and an option), but step 4 patches the game's state, unlike anything touchHLE_MJ does so far.

### What the experiment showed

Steps 3 and 4 were tried on the Galaxy S22 with an uncommitted option, `--try-two-player`. At the main menu it calls `newPeerMatchRequest:0` and stands in for the picker; `--try-two-player=send` also sets the flag. A script on the Mac played the second player: it advertised `MEGAJUMP` in peer mode, sent the handshake, answered "play stage" with "ready", and echoed the phone's positions back, shifted, as the opponent's.

* **Without the flag** (12.0.0, 16.0.3, 17.0.4): discovery, connection and hand-over worked, and the Mac's handshake moved the phone to stage select, so receiving works. The phone sent nothing at all, not even its handshake. Its stage select stayed bare, because the phone was the client waiting for a server that never chose.
* **With the flag**, 16.0.3:
  * The phone sent its handshake. With the higher number it was the bare client again; with the lower number it was the server.
  * As the server it showed the full stage select (Prima, "Sunshine Glade", 1, Play) and sent "show stage 0".
  * Play sent "play stage", and both sides entered the round. The Mac answered "ready". The round's Play button sent "go" and the round started, with a second character, the opponent, moving to the positions the Mac sent.
  * The phone sent about 120 positions a second.
  * The round ended on the ordinary Game Over (score 3,295). No result was sent, and the Mac got no further packets.
* **With the flag**, 20.0.0 and 21.0.4: the handshake opened their stage list, and tapping "Sunshine Glade" only pressed the tile. Nothing was sent and nothing started. 20.0.0 sent a position packet from the menu.
* **Not exercised:**
  * two real copies of touchHLE against each other;
  * the client role through a whole round;
  * the disconnect alert;
  * anything over the internet.

Sources for this section, read in December 2026:

8. AppAdvice, "Mega Jump Gets Remote Control And TV-Out Support": https://appadvice.com/appnn/2011/02/mega-jump-remote-control-tvout-support
9. Pocket Gamer, update 12 with TV-out: https://www.pocketgamer.com/mega-jump/perpetual-jumper-mega-jump-on-iphone-gets-new-character-and-tv-out-in-update
10. TouchArcade, "'Mega Jump' Update Hits, Adds New World And Character": https://toucharcade.com/2011/09/02/mega-jump-update-hits-adds-new-world-and-character
