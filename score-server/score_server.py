#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Score server for touchHLE_MJ.

Keeps leaderboards for games run in touchHLE_MJ. It needs Python 3.8 or later
and nothing else. See dev-docs/online.md for the protocol and for what it does
and does not protect against.

    python3 score_server.py --port 8787 --database scores.sqlite3
"""

import argparse
import hashlib
import hmac
import json
import re
import secrets
import sqlite3
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

PROTOCOL = 1
MAX_BODY_BYTES = 4096
MAX_NAME_LENGTH = 20
MAX_ID_LENGTH = 120
MAX_SCORES_PER_REQUEST = 100
INT64_MAX = 2**63 - 1
SCOPES = {"all": None, "week": 7 * 24 * 3600, "today": 24 * 3600}

SCHEMA = """
CREATE TABLE IF NOT EXISTS players (
    id TEXT PRIMARY KEY,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    created REAL NOT NULL,
    address TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS scores (
    player TEXT NOT NULL REFERENCES players(id),
    game TEXT NOT NULL,
    version TEXT NOT NULL,
    category TEXT NOT NULL,
    value INTEGER NOT NULL,
    context INTEGER NOT NULL,
    time REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS scores_board ON scores (game, version, category, time);
CREATE TABLE IF NOT EXISTS nonces (
    player TEXT NOT NULL,
    nonce TEXT NOT NULL,
    time REAL NOT NULL,
    PRIMARY KEY (player, nonce)
);
"""


class Refused(Exception):
    def __init__(self, status, message):
        super().__init__(message)
        self.status = status
        self.message = message


def clean_name(name):
    if not isinstance(name, str):
        raise Refused(400, "name must be text")
    name = re.sub(r"[\x00-\x1f\x7f]", "", name).strip()[:MAX_NAME_LENGTH]
    if not name:
        raise Refused(400, "name is empty")
    return name


def text_field(body, field):
    value = body.get(field)
    if not isinstance(value, str) or not value or len(value) > MAX_ID_LENGTH:
        raise Refused(400, f"{field} is missing or too long")
    return value


def integer_field(body, field, minimum, maximum):
    value = body.get(field, 0)
    if isinstance(value, bool) or not isinstance(value, int) or not minimum <= value <= maximum:
        raise Refused(400, f"{field} is not a whole number in range")
    return value


class Scores:
    """The database. One connection serves every request thread, so each
    request holds `lock` for as long as it uses it."""

    def __init__(self, path, limits):
        self.limits = limits
        self.lock = threading.RLock()
        self.database = sqlite3.connect(path, check_same_thread=False)
        self.database.executescript(SCHEMA)

    def register(self, body, address):
        name = clean_name(body.get("name"))
        now = time.time()
        with self.database:
            recent = self.database.execute(
                "SELECT COUNT(*) FROM players WHERE address = ? AND created > ?",
                (address, now - 3600),
            ).fetchone()[0]
            if recent >= self.limits.registrations_per_hour:
                raise Refused(429, "too many new players from this address")
            player = secrets.token_hex(8)
            key = secrets.token_hex(32)
            self.database.execute(
                "INSERT INTO players VALUES (?, ?, ?, ?, ?)", (player, key, name, now, address)
            )
        return {"player_id": player, "key": key, "name": name}

    def signed_body(self, raw, player, signature):
        """Parse a request body after checking who signed it."""
        row = self.database.execute("SELECT key FROM players WHERE id = ?", (player,)).fetchone()
        if row is None:
            raise Refused(401, "unknown player")
        expected = hmac.new(bytes.fromhex(row[0]), raw, hashlib.sha256).hexdigest()
        if not hmac.compare_digest(expected, signature.lower()):
            raise Refused(401, "bad signature")
        body = json.loads(raw)
        if not isinstance(body, dict):
            raise Refused(400, "the body must be a JSON object")
        now = time.time()
        sent = body.get("sent")
        if not isinstance(sent, (int, float)) or abs(now - sent) > self.limits.clock_tolerance:
            raise Refused(400, "the request is too old or the clocks disagree")
        nonce = text_field(body, "nonce")
        with self.database:
            self.database.execute(
                "DELETE FROM nonces WHERE time < ?", (now - 2 * self.limits.clock_tolerance,)
            )
            try:
                self.database.execute("INSERT INTO nonces VALUES (?, ?, ?)", (player, nonce, now))
            except sqlite3.IntegrityError:
                raise Refused(409, "this request was already received") from None
        return body

    def rename(self, raw, player, signature):
        body = self.signed_body(raw, player, signature)
        name = clean_name(body.get("name"))
        with self.database:
            self.database.execute("UPDATE players SET name = ? WHERE id = ?", (name, player))
        return {"name": name}

    def forget(self, raw, player, signature):
        self.signed_body(raw, player, signature)
        with self.database:
            self.database.execute("DELETE FROM scores WHERE player = ?", (player,))
            self.database.execute("DELETE FROM nonces WHERE player = ?", (player,))
            self.database.execute("DELETE FROM players WHERE id = ?", (player,))
        return {"forgotten": True}

    def forget_by_operator(self, player):
        """Delete a player and their scores. Returns whether there was one."""
        with self.database:
            self.database.execute("DELETE FROM scores WHERE player = ?", (player,))
            self.database.execute("DELETE FROM nonces WHERE player = ?", (player,))
            return self.database.execute("DELETE FROM players WHERE id = ?", (player,)).rowcount > 0

    def submit(self, raw, player, signature):
        body = self.signed_body(raw, player, signature)
        game = text_field(body, "game")
        version = text_field(body, "version")
        category = text_field(body, "category")
        value = integer_field(body, "value", 0, min(INT64_MAX, self.limits.max_score))
        context = integer_field(body, "context", 0, INT64_MAX)
        now = time.time()
        with self.database:
            last, in_hour = self.database.execute(
                "SELECT MAX(time), SUM(time > ?) FROM scores WHERE player = ? AND game = ?"
                " AND version = ? AND category = ?",
                (now - 3600, player, game, version, category),
            ).fetchone()
            if last is not None and now - last < self.limits.min_seconds_between_scores:
                raise Refused(429, "scores are arriving faster than rounds can be played")
            if (in_hour or 0) >= self.limits.scores_per_hour:
                raise Refused(429, "too many scores this hour")
            self.database.execute(
                "INSERT INTO scores VALUES (?, ?, ?, ?, ?, ?, ?)",
                (player, game, version, category, value, context, now),
            )
        board = self.board(game, version, category, "all", MAX_SCORES_PER_REQUEST)
        rank = next((entry["rank"] for entry in board if entry["player_id"] == player), None)
        return {"accepted": True, "rank": rank}

    def boards(self, game, version):
        """The leaderboards of a game version that have scores."""
        rows = self.database.execute(
            "SELECT category, COUNT(DISTINCT player), MAX(time) FROM scores"
            " WHERE game = ? AND version = ? GROUP BY category ORDER BY category",
            (game, version),
        ).fetchall()
        return [
            {"category": category, "players": players, "latest": latest}
            for category, players, latest in rows
        ]

    def board(self, game, version, category, scope, limit):
        """The best score of each player. Without a category, the one of this
        game version that was posted to most recently."""
        if scope not in SCOPES:
            raise Refused(400, "scope must be all, week or today")
        since = 0 if SCOPES[scope] is None else time.time() - SCOPES[scope]
        if category is None:
            latest = self.database.execute(
                "SELECT category FROM scores WHERE game = ? AND version = ?"
                " ORDER BY time DESC LIMIT 1",
                (game, version),
            ).fetchone()
            if latest is None:
                return []
            category = latest[0]
        rows = self.database.execute(
            "SELECT scores.player, players.name, scores.value, scores.context, scores.time"
            " FROM scores JOIN players ON players.id = scores.player"
            " WHERE game = ? AND version = ? AND category = ? AND scores.time >= ?"
            " ORDER BY scores.value DESC, scores.time ASC",
            (game, version, category, since),
        ).fetchall()
        best = []
        seen = set()
        for player, name, value, context, when in rows:
            if player in seen:
                continue
            seen.add(player)
            best.append(
                {
                    "rank": len(best) + 1,
                    "player_id": player,
                    "name": name,
                    "value": value,
                    "context": context,
                    "time": when,
                }
            )
            if len(best) >= limit:
                break
        return best


class Handler(BaseHTTPRequestHandler):
    server_version = "touchHLE_MJ-scores/1"
    protocol_version = "HTTP/1.0"

    def reply(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def handle_request(self, action):
        try:
            with self.server.scores.lock:
                result = action()
            self.reply(200, result)
        except Refused as refusal:
            self.reply(refusal.status, {"error": refusal.message})
        except (ValueError, UnicodeDecodeError):
            self.reply(400, {"error": "the request could not be read"})

    def do_GET(self):
        url = urlparse(self.path)
        query = {key: values[0] for key, values in parse_qs(url.query).items()}
        scores = self.server.scores
        if url.path == "/v1/health":
            self.handle_request(
                lambda: {"ok": True, "service": "touchHLE_MJ score server", "protocol": PROTOCOL}
            )
        elif url.path == "/v1/scores":

            def board():
                limit = max(1, min(MAX_SCORES_PER_REQUEST, int(query.get("limit", "25"))))
                entries = scores.board(
                    text_field(query, "game"),
                    text_field(query, "version"),
                    text_field(query, "category") if "category" in query else None,
                    query.get("scope", "all"),
                    limit,
                )
                return {"scores": entries}

            self.handle_request(board)
        elif url.path == "/v1/boards":
            self.handle_request(
                lambda: {
                    "boards": scores.boards(text_field(query, "game"), text_field(query, "version"))
                }
            )
        else:
            self.reply(404, {"error": "no such address"})

    def do_POST(self):
        url = urlparse(self.path)
        scores = self.server.scores
        length = int(self.headers.get("Content-Length") or 0)
        if length > MAX_BODY_BYTES:
            self.reply(413, {"error": "the request is too large"})
            return
        raw = self.rfile.read(length)
        player = self.headers.get("X-Player", "")
        signature = self.headers.get("X-Signature", "")
        address = self.client_address[0]
        if url.path == "/v1/players":
            self.handle_request(lambda: scores.register(json.loads(raw), address))
        elif url.path == "/v1/players/name":
            self.handle_request(lambda: scores.rename(raw, player, signature))
        elif url.path == "/v1/players/forget":
            self.handle_request(lambda: scores.forget(raw, player, signature))
        elif url.path == "/v1/scores":
            self.handle_request(lambda: scores.submit(raw, player, signature))
        else:
            self.reply(404, {"error": "no such address"})

    def log_message(self, format, *args):
        if not self.server.quiet:
            super().log_message(format, *args)


def main():
    parser = argparse.ArgumentParser(description="Score server for touchHLE_MJ.")
    parser.add_argument("--host", default="0.0.0.0", help="address to listen on")
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--database", default="scores.sqlite3")
    parser.add_argument("--quiet", action="store_true", help="do not log requests")
    parser.add_argument("--max-score", type=int, default=INT64_MAX)
    parser.add_argument("--min-seconds-between-scores", type=float, default=5.0)
    parser.add_argument("--scores-per-hour", type=int, default=240)
    parser.add_argument("--registrations-per-hour", type=int, default=20)
    parser.add_argument("--clock-tolerance", type=float, default=600.0)
    parser.add_argument(
        "--forget",
        metavar="PLAYER_ID",
        help="delete this player and their scores from the database, then exit",
    )
    limits = parser.parse_args()

    if limits.forget:
        found = Scores(limits.database, limits).forget_by_operator(limits.forget)
        print("Deleted." if found else "There is no such player.")
        return

    server = ThreadingHTTPServer((limits.host, limits.port), Handler)
    server.scores = Scores(limits.database, limits)
    server.quiet = limits.quiet
    print(f"touchHLE_MJ score server listening on {limits.host}:{limits.port}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
