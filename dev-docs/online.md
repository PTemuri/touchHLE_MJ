# Online scores

Mega Jump's online services are gone: OpenFeint closed in 2012, the game is no longer in the App Store, and Game Center does not serve it. touchHLE_MJ can stand in for the leaderboards with a small score server that you run yourself, at home or on Cloudflare.

Everything else the game sends still goes nowhere. The only network traffic is between touchHLE and the score server you name.

## Using it

**1. Run a server.** There are two, which behave the same:

* On a computer the phones can reach, with Python 3.8 or later and nothing else:

  ```
  python3 score-server/score_server.py --port 8787 --database scores.sqlite3
  ```

* On Cloudflare Workers, for a server anyone can reach. See [Hosting on Cloudflare](#hosting-on-cloudflare).

**2. Point touchHLE at it.** In the Android app, tap "Online" on the library screen and enter the server's address, for example `http://192.168.1.20:8787` or `https://touchhle-mj-scores.example.workers.dev`, and the name to show for your scores. On a computer, pass `--score-server=ADDRESS --player-name=Ann`.

One address and name serve every game. To give one build another server or name, set them in that build's Options in the Android app; they take the place of those in "Online" for that build only. On a computer, put a line for every app in `touchHLE_options.txt` next to `touchHLE_apps`, and give one app its own line after it:

```
*: --score-server=http://192.168.1.20:8787 --player-name=Ann
com.getsetgames.megajump: --player-name=Ann2
```

The app's own line comes after the line for every app, and options given on the command line come last, so each can change what the one before set.

**3. Play.** Scores are posted at the end of a round. Leave the address empty to play offline as before.

**4. Look at the scores without playing.** On Android, "Scores" on the library screen lists the leaderboards of every build in the library, read from the server each one uses, and the "High scores" home screen widget shows them one at a time. Both use the same `GET /v1/boards` and `GET /v1/scores` requests as the games; see [android-app.md](android-app.md).

The first time touchHLE talks to a server, the server gives that copy of touchHLE a player identity. It is kept in `touchHLE_scores.json` next to `touchHLE_apps`. Delete that file and you are a new player to the server.

To be removed from a server, tap "Forget me…" in "Online" on Android. touchHLE sends the signed `/v1/players/forget` request, the server deletes the player and all their scores, and touchHLE drops the identity for that server. The server's operator can do the same with `--forget PLAYER` (Python) or by deleting the player's rows (Cloudflare).

Leaderboards are kept per game and per game version: a score from 2.0.7 is never listed against one from 16.0.3.

## What each Mega Jump version does with it

| Version | Scores posted after a round | Where they are shown |
|---|---|---|
| 2.0.2 | score, height, coins | The OpenFeint button opens the leaderboard screen. |
| 2.0.7 | score, height, coins | The OpenFeint button opens the leaderboard screen. |
| 12.0.0 | score, height, coins | The OpenFeint button in the settings bar opens the leaderboard screen. |
| 16.0.3 | the weekly score, with the character used | The game's own "Weekly rank" box on the Game Over screen shows the three best players with their characters. The Game Center button in the settings bar leads to the leaderboard screen. |

The leaderboard screen is touchHLE's. It lists the best score of each player and steps through the leaderboards of that game version with "Next". Your own score is highlighted, and shown in the last row when it is not among the best. The screen is drawn over one of the game's own wallpapers where the build has one (2.0.7 and later) and over its launch picture otherwise, with a heading and a panel in the colours of the game's own screens. The achievements screen says that there are none.

Every player on a server counts as a friend of every other, so "friends" leaderboards show everyone.

The game's own `megajump.net` addresses are for start-up data, purchases, referral codes and news pictures, not for scores. They stay unreachable.

2.0 and 16.0.2 have not been tried with a score server; they are close relatives of 2.0.2 and 16.0.3.

Not done: achievements, challenges, multiplayer matches, and OpenFeint's dashboard beyond leaderboards.

## How it is wired

* 16.0.x posts and loads scores with Game Center's own classes, which are implemented in `src/frameworks/game_kit`: `GKLocalPlayer`, `GKPlayer`, `GKScore`, `GKLeaderboard`, `GKLeaderboardViewController` and `GKAchievementViewController`. Without a score server `+[GKLocalPlayer localPlayer]` is `nil`, which apps take to mean that Game Center is not available.
* Older versions post through OpenFeint, and OpenFeint is also what signs 16.0.x in to Game Center. The OpenFeint classes are fakes that ignore every message. `game_kit/openfeint.rs` handles the few class methods that matter: `initializeWithProductKey:…andDelegates:` (sign in, then tell the delegate `userLoggedInToGameCenter`), `isLoggedIntoGameCenter`, `getGameCenterLeaderboardCategory:` (read from the app's `OFGameCenter.plist`), `+[OFHighScoreService setHighScore:…forLeaderboard:…]` (post the score), `+[OFAchievementService queueUpdateAchievement:andPercentComplete:…]`, `updateAchievement:…` and `unlockAchievement:` (report the achievement under the Game Center identifier from `OFGameCenter.plist`), and `launchDashboard…` (show the leaderboard or achievements screen). `GKAchievement` reports to the server as well.
* Game Center hands results to completion handlers, which are blocks. `src/libc/blocks.rs` is a blocks runtime: `_Block_copy`, `_Block_release`, `_Block_object_assign`, `_Block_object_dispose`, the block classes, and `dispatch_async`, which runs the block on the main thread on the next turn of the run loop.
* Requests run on their own threads (`game_kit/score_service.rs`) and the replies are picked up by the main run loop, so a slow or missing server never stalls the game. If the server cannot be reached, or refuses a request, the game carries on offline. An `https://` server is checked against the certificate authorities that Mozilla trusts, which are built in.

## Protocol

HTTP with JSON bodies. Version 1.

| Request | Body or query | Reply |
|---|---|---|
| `GET /v1/health` | | `{"ok": true, "service": …, "protocol": 1}` |
| `POST /v1/players` | `{"name"}` | `{"player_id", "key", "name"}` |
| `POST /v1/players/name` (signed) | `{"name"}` | `{"name"}` |
| `POST /v1/players/forget` (signed) | `{}` | `{"forgotten": true}` |
| `POST /v1/scores` (signed) | `{"game", "version", "category", "value", "context"}` | `{"accepted": true, "best"}` |
| `GET /v1/scores` | `game`, `version`, `category`, `scope` (`all` or `week`), `limit`, optional `player` | `{"scores": [{"rank", "player_id", "name", "value", "context", "time"}], "own"}` |
| `GET /v1/boards` | `game`, `version` | `{"boards": [{"category"}]}` |
| `POST /v1/achievements` (signed) | `{"game", "version", "achievement", "percent"}` | `{"accepted": true, "percent"}` |
| `GET /v1/achievements` | `game`, `version`, `player` | `{"achievements": [{"achievement", "percent", "time"}]}` |

A signed request also carries `"sent"` (seconds since 1970) in its body, and two headers: `X-Player` with the player id and `X-Signature` with the HMAC-SHA256 of the body under the player's key, in hexadecimal. A refused request gets a 4xx status and `{"error": …}`.

* `game` is the bundle identifier, `version` the bundle version, `category` the Game Center leaderboard category. `context` is whatever the game attaches to a score; Mega Jump 16 uses it for the character.
* A leaderboard lists each player's best score. `"best"` in the reply to a post says whether the score was that player's best so far.
* `scope=week` is the current ISO week in UTC, Monday to Sunday. `scope=today` is accepted and answered with the week.
* `"own"` is the asking player's score when `player` is given and that player is not in the list, without a rank; otherwise it is `null`.
* Scores and contexts are whole numbers from 0 to 2^53 − 1.
* `achievement` is the Game Center achievement identifier, and `percent` a whole number from 0 to 100. The server keeps the highest percentage each player has reported for each achievement, and `"percent"` in the reply is that one. A player can have up to 200 achievements in one game version.

`score-server/test_protocol.py ADDRESS` checks a running server against all of this.

## What the protection does and does not do

It does:

* Tie each score to the install that registered. Nobody can post under your identity without the key in your `touchHLE_scores.json`.
* Refuse a captured request that is sent again: each signed request must be newer than the last one accepted from that player for that leaderboard, and not more than ten minutes off the server's clock.
* Limit how often an install posts to one leaderboard (one score every 5 seconds, 240 an hour) and how many players one address registers (20 an hour).
* Bound scores (`--max-score`, `MAX_SCORE`) and the size of names and requests.
* With an `https://` address, encrypt the connection and make sure it is your server answering.

It does not:

* Hide anything on an `http://` address, which can be read and altered by anyone on the path. Use that only on a network you trust.
* Prove that a score was really played. The game runs on the player's own device, so a modified touchHLE can post any score within the limits. This is true of every leaderboard whose client runs on the player's device.
* Identify people. A name is whatever the player typed, and two players can use the same one.
* Stop someone from using up a free hosting allowance by sending many requests.

## What the server stores

| Data | Why | Kept |
|---|---|---|
| Player id, key and name | To list and verify scores | Until the player is deleted |
| The address the player registered from | To limit registrations per address | Until the player is deleted |
| Each player's best score on each leaderboard, all-time and for each week, with its context and time | The leaderboards | All-time: until the player is deleted. Weekly: 12 weeks on Cloudflare; until pruned with `--prune WEEKS` on the Python server |
| When the player last posted to each leaderboard, and how often this hour | To refuse repeats and floods | Until the player is deleted |
| The highest percentage the player reached on each achievement, and when | The achievements screens | Until the player is deleted |

Scores that are not a player's best are not kept. The Python server prints one line per request to its terminal unless started with `--quiet`; Cloudflare keeps its own request logs according to its terms.

To remove a player and all their scores, the operator runs one of:

```
python3 score-server/score_server.py --database scores.sqlite3 --forget PLAYER_ID
npx wrangler d1 execute touchhle-mj-scores --remote --command "DELETE FROM best WHERE player = 'PLAYER_ID'; DELETE FROM achievements WHERE player = 'PLAYER_ID'; DELETE FROM players WHERE id = 'PLAYER_ID'"
```

The player id is in the player's `touchHLE_scores.json` and in touchHLE's log ("Signed in to the score server as …"). Players can also remove themselves with "Forget me…" in the Android app, which sends the signed forget request.

Before a server is opened to people you do not know, they should be told the above.

## Hosting on Cloudflare

`score-server/cloudflare` is the same server as a Cloudflare Worker with a D1 database. It fits Cloudflare's free plan. You need a Cloudflare account and Node.js.

```
cd score-server/cloudflare
npm install
npx wrangler login
npx wrangler d1 create touchhle-mj-scores
```

The last command prints a `database_id`. Copy `wrangler.toml` to `wrangler.local.toml`, which git ignores, and put the id in it. Then:

```
npx wrangler d1 execute touchhle-mj-scores --remote --file=schema.sql --config wrangler.local.toml
npx wrangler deploy --config wrangler.local.toml
python3 ../test_protocol.py https://touchhle-mj-scores.YOUR-SUBDOMAIN.workers.dev
```

`wrangler deploy` prints the address. That address, with `https://`, is what goes into "Online" in the app.

To update a server that is already running, run the same `d1 execute` and `deploy` commands again: the schema only adds the tables that are missing, such as `achievements` for a server set up before achievements were kept.

To try it without an account, `npx wrangler d1 execute touchhle-mj-scores --local --file=schema.sql` and `npx wrangler dev` run it on your computer with a local database.

### What it costs in Cloudflare's terms

The free plan allows 100,000 requests a day, and for D1 5 million rows read and 100,000 rows written a day. D1 counts every row a query touches, including index rows, so the tables are laid out to touch few: one row per player per leaderboard holding that player's best, and an index that keeps each leaderboard sorted. Measured with `wrangler dev` on a leaderboard of 5,000 players:

| Request | Rows read | Rows written |
|---|---|---|
| Top 10 of a leaderboard | 20 | 0 |
| Top 10 and the player's own score | 21 | 0 |
| List of leaderboards | one per leaderboard | 0 |
| A score that is not a new best | 7 | 1 |
| A new all-time and weekly best | 8 | 4 |
| A player's first score on a leaderboard | 2 | 6 |
| Register | 1 | 2 |

Listing reads two rows per entry shown however many players there are. A round of Mega Jump is one to three posts and usually a view or two, so the 100,000 requests are used up long before the row allowances.

Every reply carries the rows it cost in `X-Rows-Read` and `X-Rows-Written`.

### What happens at a limit

Nothing is charged and nothing stored is lost; requests fail until 00:00 UTC.

| Limit reached | Cloudflare's answer | What players see |
|---|---|---|
| 100,000 requests in a day | Error 1027 in place of every reply | Scores posted meanwhile are lost. The leaderboard screen says the server could not be reached. New players cannot register. The games play on. |
| D1 rows read or written in a day | Every database query fails; the Worker answers 503 | The same |
| 10 ms of processor time in one request | Error 1102 for that request | That one request fails |

Cloudflare sends an email when a D1 limit is reached. Moving to the paid plan lifts the limits within minutes.

### Other free hosts

What free hosting offered in December 2026, from the providers' own pages where they could be found. These terms change; check before choosing.

| Option | Fit | Notes |
|---|---|---|
| A computer at home or a Raspberry Pi | Works with the Python server | No cost. Reachable from outside only with port forwarding or a VPN. |
| Oracle Cloud "Always Free" virtual machine | Runs the Python server unchanged | A real Linux machine. The free allowance was reportedly cut to 2 cores and 12 GB in August 2026, and Oracle reclaims machines it considers idle (under 20% CPU for a week), which a score server would be. It would need a certificate and a proxy for `https://`. |
| PythonAnywhere free account | Possible with small changes | One web app, 512 MB of disk that persists, so SQLite works. The app has to be adapted to WSGI and renewed every month or it expires. |
| Render free web service | Poor | Sleeps after 15 minutes without traffic and takes up to a minute to wake. Its disk is wiped on every restart, so SQLite is lost, and its free Postgres expires after 30 days. |

Sources: [Cloudflare Workers limits](https://developers.cloudflare.com/workers/platform/limits/), [Workers errors](https://developers.cloudflare.com/workers/observability/errors/), [D1 pricing](https://developers.cloudflare.com/d1/platform/pricing/), [D1 limit enforcement](https://developers.cloudflare.com/changelog/post/2026-09-01-d1-free-tier-limit-enforcement/), [Oracle Always Free resources](https://docs.oracle.com/en-us/iaas/Content/FreeTier/resourceref.htm), [InfoQ on Oracle's 2026 limits](https://infoq.com/news/2026/07/oracle-cloud-free-tier-limits/), [PythonAnywhere free accounts](https://help.pythonanywhere.com/pages/FreeAccountsFeatures/), [Render free instances](https://render.com/docs/free).
