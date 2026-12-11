# Online scores

Mega Jump's online services are gone: OpenFeint closed in 2012, the game is no longer in the App Store, and Game Center does not serve it. touchHLE_MJ can stand in for the leaderboards with a small score server that you run yourself.

Everything else the game sends still goes nowhere. The only network traffic is between touchHLE and the score server you name.

## Using it

**1. Run the server** on a computer that the phones can reach. It needs Python 3.8 or later and nothing else.

```
python3 score-server/score_server.py --port 8787 --database scores.sqlite3
```

**2. Point touchHLE at it.** In the Android app, tap "Online" on the library screen and enter the server's address, for example `http://192.168.1.20:8787`, and the name to show for your scores. On a computer, pass `--score-server=http://192.168.1.20:8787 --player-name=Ann`.

**3. Play.** Scores are posted at the end of a round. Leave the address empty to play offline as before.

The first time touchHLE talks to a server, the server gives that copy of touchHLE a player identity. It is kept in `touchHLE_scores.json` next to `touchHLE_apps`. Delete that file and you are a new player to the server.

Leaderboards are kept per game and per game version: a score from 2.0.7 is never listed against one from 16.0.3.

## What each Mega Jump version does with it

| Version | Scores posted after a round | Where they are shown |
|---|---|---|
| 2.0.2 | score, height, coins | The OpenFeint button opens the leaderboard screen. |
| 2.0.7 | score, height, coins | The OpenFeint button opens the leaderboard screen. |
| 12.0.0 | score, height, coins | The OpenFeint button in the settings bar opens the leaderboard screen. |
| 16.0.3 | the weekly score, with the character used | The game's own "Weekly rank" box on the Game Over screen shows the three best players with their characters. The Game Center button in the settings bar leads to the leaderboard screen. |

The leaderboard screen is touchHLE's. It lists the best score of each player, highlights yours, and steps through the leaderboards of that game version with "Next". It is drawn over one of the game's own wallpapers where the build has one (2.0.7 and later) and over its launch picture otherwise, with a heading and a panel in the colours of the game's own screens. The achievements screen says that there are none.

Every player on a server counts as a friend of every other, so "friends" leaderboards show everyone.

The game's own `megajump.net` addresses are for start-up data, purchases, referral codes and news pictures, not for scores. They stay unreachable.

2.0 and 16.0.2 have not been tried with a score server; they are close relatives of 2.0.2 and 16.0.3.

Not done: achievements, challenges, multiplayer matches, and OpenFeint's dashboard beyond leaderboards.

## How it is wired

* 16.0.x posts and loads scores with Game Center's own classes, which are implemented in `src/frameworks/game_kit`: `GKLocalPlayer`, `GKPlayer`, `GKScore`, `GKLeaderboard`, `GKLeaderboardViewController` and `GKAchievementViewController`. Without a score server `+[GKLocalPlayer localPlayer]` is `nil`, which apps take to mean that Game Center is not available.
* Older versions post through OpenFeint, and OpenFeint is also what signs 16.0.x in to Game Center. The OpenFeint classes are fakes that ignore every message. `game_kit/openfeint.rs` handles the few class methods that matter: `initializeWithProductKey:…andDelegates:` (sign in, then tell the delegate `userLoggedInToGameCenter`), `isLoggedIntoGameCenter`, `getGameCenterLeaderboardCategory:` (read from the app's `OFGameCenter.plist`), `+[OFHighScoreService setHighScore:…forLeaderboard:…]` (post the score) and `launchDashboard…` (show the leaderboard screen).
* Game Center hands results to completion handlers, which are blocks. `src/libc/blocks.rs` is a blocks runtime: `_Block_copy`, `_Block_release`, `_Block_object_assign`, `_Block_object_dispose`, the block classes, and `dispatch_async`, which runs the block on the main thread on the next turn of the run loop.
* Requests run on their own threads (`game_kit/score_service.rs`) and the replies are picked up by the main run loop, so a slow or missing server never stalls the game. If the server cannot be reached the game carries on offline.

## Protocol

Plain HTTP, JSON bodies. Version 1.

| Request | Body or query | Reply |
|---|---|---|
| `GET /v1/health` | | `{"ok": true, "service": …, "protocol": 1}` |
| `POST /v1/players` | `{"name"}` | `{"player_id", "key", "name"}` |
| `POST /v1/players/name` (signed) | `{"name"}` | `{"name"}` |
| `POST /v1/players/forget` (signed) | `{}` | `{"forgotten": true}` |
| `POST /v1/scores` (signed) | `{"game", "version", "category", "value", "context"}` | `{"accepted": true, "rank"}` |
| `GET /v1/scores` | `game`, `version`, optional `category`, `scope` (`all`, `week`, `today`), `limit` | `{"scores": [{"rank", "player_id", "name", "value", "context", "time"}]}` |
| `GET /v1/boards` | `game`, `version` | `{"boards": [{"category", "players", "latest"}]}` |

A signed request also carries `"nonce"` (any text not used before) and `"sent"` (seconds since 1970) in its body, and two headers: `X-Player` with the player id and `X-Signature` with the HMAC-SHA256 of the body under the player's key, in hexadecimal. A refused request gets a 4xx status and `{"error": …}`.

`game` is the bundle identifier, `version` the bundle version, `category` the Game Center leaderboard category. `context` is whatever the game attaches to a score; Mega Jump 16 uses it for the character.

## What the protection does and does not do

It does:

* Tie each score to the install that registered. Nobody can post under your identity without the key in your `touchHLE_scores.json`.
* Refuse a captured request that is sent again, and one whose clock is more than ten minutes off.
* Limit how often an install posts to one leaderboard (one score every 5 seconds, 240 an hour) and how many players one address registers (20 an hour).
* Bound scores (`--max-score`) and the size of names and requests.

It does not:

* Hide anything. Plain HTTP can be read and altered by anyone on the path. Use it on a network you trust.
* Prove that a score was really played. The game runs on the player's own device, so a modified touchHLE can post any score within the limits. This is true of every leaderboard whose client runs on the player's device.
* Identify people. A name is whatever the player typed, and two players can use the same one.

## What the server stores

| Data | Why | Kept |
|---|---|---|
| Player id, key and name | To list and verify scores | Until the player is deleted |
| The address the player registered from | To limit registrations per address | Until the player is deleted |
| Each accepted score with its game, version, leaderboard, context and time | The leaderboards | Until the player is deleted |
| The nonces of recent signed requests | To refuse repeats | 20 minutes |

Nothing else is logged to the database. The server prints one line per request to its terminal unless started with `--quiet`.

To remove a player and all their scores, the operator runs:

```
python3 score-server/score_server.py --database scores.sqlite3 --forget PLAYER_ID
```

The player id is in the player's `touchHLE_scores.json` and in touchHLE's log ("Signed in to the score server as …"). The protocol also has a signed "forget me" request, which touchHLE does not offer in its interface yet.

Before a server is opened to people you do not know, they should be told the above.

## Hosting

Today this is for a server on your own network: touchHLE speaks plain HTTP only, and public hosts serve HTTPS. A public server needs TLS in touchHLE's client first.

What free hosting offered in December 2026, from the providers' own pages where they could be found. These terms change; check before choosing.

| Option | Fit | Notes |
|---|---|---|
| A computer at home or a Raspberry Pi | Works today | No cost and no changes. Reachable from outside only with port forwarding or a VPN. |
| Cloudflare Workers with D1 | Best fit for a public server | 100,000 requests a day and a 5 GB database on the free plan, no sleeping. The server would have to be rewritten in JavaScript for Workers. Daily database limits have been enforced since September 2026. |
| Oracle Cloud "Always Free" virtual machine | Runs the Python server unchanged | A real Linux machine. The free allowance was reportedly cut to 2 cores and 12 GB in August 2026, and Oracle reclaims machines it considers idle (under 20% CPU for a week), which a score server would be. |
| PythonAnywhere free account | Possible with small changes | One web app, 512 MB of disk that persists, so SQLite works. The app has to be adapted to WSGI and renewed every month or it expires. |
| Render free web service | Poor | Sleeps after 15 minutes without traffic and takes up to a minute to wake. Its disk is wiped on every restart, so SQLite is lost, and its free Postgres expires after 30 days. |

Sources: [Cloudflare D1 limits](https://developers.cloudflare.com/d1/platform/limits/), [Cloudflare Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/), [Cloudflare D1 limit enforcement](https://developers.cloudflare.com/changelog/post/2026-09-01-d1-free-tier-limit-enforcement/), [Oracle Always Free resources](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm), [InfoQ on Oracle's 2026 limits](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/), [PythonAnywhere free accounts](https://help.pythonanywhere.com/pages/FreeAccountsFeatures/), [Render free instances](https://render.com/docs/free).
