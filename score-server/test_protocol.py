#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Checks a touchHLE_MJ score server against the protocol in
dev-docs/online.md.

    python3 test_protocol.py http://127.0.0.1:8787

It works on the Python server and on the Workers one alike, with their
default limits. It makes up a game of its own, so it can be pointed at a
server that is in use; the three players it registers are deleted at the end.
The Workers server reports how many database rows each request read and
wrote, and the largest of those are printed.
"""

import hashlib
import hmac
import json
import secrets
import sys
import time
import urllib.error
import urllib.request

BASE = sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://127.0.0.1:8787"
GAME = "test.touchhle-mj." + secrets.token_hex(4)
VERSION = "1.0"
rows = {}


def call(path, body=None, player=None, raw=None):
    data = raw if raw is not None else (json.dumps(body).encode() if body is not None else None)
    headers = {"Content-Type": "application/json", "User-Agent": "touchHLE_MJ-test"}
    if player is not None:
        headers["X-Player"] = player["player_id"]
        headers["X-Signature"] = hmac.new(
            bytes.fromhex(player["key"]), data, hashlib.sha256
        ).hexdigest()
    request = urllib.request.Request(BASE + path, data=data, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            status, reply_headers, text = reply.status, reply.headers, reply.read()
    except urllib.error.HTTPError as error:
        status, reply_headers, text = error.code, error.headers, error.read()
    kind = path.split("?")[0] + (" POST" if data is not None else " GET")
    for header in ("X-Rows-Read", "X-Rows-Written"):
        if reply_headers.get(header) is not None:
            key = (kind, header)
            rows[key] = max(rows.get(key, 0), int(reply_headers[header]))
    return status, json.loads(text)


def signed(extra):
    return dict(extra, sent=time.time())


def post(player, category, value, context=0):
    body = signed(
        {"game": GAME, "version": VERSION, "category": category, "value": value, "context": context}
    )
    return call("/v1/scores", body, player)


def board(category, scope="all", limit=25, player=None):
    path = f"/v1/scores?game={GAME}&version={VERSION}&category={category}&scope={scope}&limit={limit}"
    if player is not None:
        path += "&player=" + player["player_id"]
    return call(path)


def check(what, got, wanted):
    if got != wanted:
        print(f"FAIL {what}: got {got!r}, wanted {wanted!r}")
        sys.exit(1)
    print(f"ok   {what}")


status, health = call("/v1/health")
check("health", (status, health.get("ok"), health.get("protocol")), (200, True, 1))

players = []
for name in ("  Ann\n", "Bob", "Cy"):
    status, player = call("/v1/players", {"name": name})
    check(f"register {name.strip()}", (status, len(player.get("key", ""))), (200, 64))
    players.append(player)
ann, bob, cy = players
check("name is cleaned", ann["name"], "Ann")

check("first score", post(ann, "score", 100, 3), (200, {"accepted": True, "best": True}))
check("another board at once", post(ann, "coins", 7)[0], 200)
check("too soon on one board", post(ann, "score", 150)[0], 429)
check("second player", post(bob, "score", 250)[0], 200)
check("third player", post(cy, "score", 50, 9)[0], 200)

status, listing = board("score")
check(
    "sorted with ranks and names",
    [(e["rank"], e["name"], e["value"], e["context"]) for e in listing["scores"]],
    [(1, "Bob", 250, 0), (2, "Ann", 100, 3), (3, "Cy", 50, 9)],
)
check("own is not repeated when listed", board("score", player=ann)[1]["own"], None)
status, listing = board("score", limit=1, player=cy)
check(
    "limit, and own outside it",
    ([e["name"] for e in listing["scores"]], listing["own"]["value"], listing["own"]["context"]),
    (["Bob"], 50, 9),
)
check("weekly board", [e["name"] for e in board("score", "week")[1]["scores"]], ["Bob", "Ann", "Cy"])
check("empty board", board("nothing")[1], {"scores": [], "own": None})
check("bad scope", board("score", "year")[0], 400)
status, listing = call(f"/v1/boards?game={GAME}&version={VERSION}")
check("boards", [b["category"] for b in listing["boards"]], ["coins", "score"])

body = json.dumps(
    signed({"game": GAME, "version": VERSION, "category": "replay", "value": 1})
).encode()
check("signed by someone else", call("/v1/scores", player=bob, raw=body + b" ")[0], 200)
impostor = dict(ann, key=bob["key"])
check("bad signature", call("/v1/scores", player=impostor, raw=body)[0], 401)
check("accepted once", call("/v1/scores", player=ann, raw=body)[0], 200)
check("refused when repeated", call("/v1/scores", player=ann, raw=body)[0], 409)
stale = dict(signed({"game": GAME, "version": VERSION, "category": "stale", "value": 1}))
stale["sent"] -= 5000
check("too old", call("/v1/scores", stale, ann)[0], 400)
check("unknown player", post(dict(ann, player_id="0" * 16), "score", 1)[0], 401)
check("score too large", post(ann, "large", 2**53)[0], 400)
check("score not a number", post(ann, "large", "12")[0], 400)

print("     (waiting for the pause between scores)")
time.sleep(5.5)
check("lower score later", post(ann, "score", 90), (200, {"accepted": True, "best": False}))
check("best is kept", board("score")[1]["scores"][1]["value"], 100)
time.sleep(5.5)
check("higher score", post(ann, "score", 300, 4), (200, {"accepted": True, "best": True}))
check(
    "new order",
    [(e["name"], e["value"], e["context"]) for e in board("score")[1]["scores"]],
    [("Ann", 300, 4), ("Bob", 250, 0), ("Cy", 50, 9)],
)

def achieve(player, achievement, percent):
    body = signed(
        {"game": GAME, "version": VERSION, "achievement": achievement, "percent": percent}
    )
    return call("/v1/achievements", body, player)


def achievements(player):
    path = f"/v1/achievements?game={GAME}&version={VERSION}&player={player['player_id']}"
    status, listing = call(path)
    return status, [(a["achievement"], a["percent"]) for a in listing.get("achievements", [])]


check("achievement", achieve(ann, "ach.one", 40), (200, {"accepted": True, "percent": 40}))
check("lower percentage keeps the higher", achieve(ann, "ach.one", 20)[1]["percent"], 40)
check("achievement completed", achieve(ann, "ach.one", 100)[1]["percent"], 100)
check("second achievement", achieve(ann, "ach.two", 100)[0], 200)
check("another player's achievement", achieve(bob, "ach.one", 10)[0], 200)
check("percentage over 100", achieve(ann, "ach.three", 101)[0], 400)
check("achievements of a player", achievements(ann), (200, [("ach.one", 100), ("ach.two", 100)]))
check("achievements of another", achievements(bob), (200, [("ach.one", 10)]))
check(
    "achievements need a player",
    call(f"/v1/achievements?game={GAME}&version={VERSION}")[0],
    400,
)
body = json.dumps(
    signed({"game": GAME, "version": VERSION, "achievement": "ach.one", "percent": 100})
).encode()
check("achievement accepted once", call("/v1/achievements", player=ann, raw=body)[0], 200)
check("achievement refused when repeated", call("/v1/achievements", player=ann, raw=body)[0], 409)

rename = signed({"name": "Annie"})
check("rename", call("/v1/players/name", rename, ann), (200, {"name": "Annie"}))
check("rename refused when repeated", call("/v1/players/name", rename, ann)[0], 409)
check("new name is listed", board("score")[1]["scores"][0]["name"], "Annie")

for player in players:
    check("forget", call("/v1/players/forget", signed({}), player), (200, {"forgotten": True}))
check("scores are gone", board("score")[1]["scores"], [])
check("achievements are gone", achievements(ann), (200, []))
check("forgotten player cannot post", post(ann, "score", 1)[0], 401)

if rows:
    print("\nMost database rows read and written by one request:")
    for (kind, header), count in sorted(rows.items()):
        print(f"  {kind:28} {header[2:]:13} {count}")
print("\nAll checks passed.")
