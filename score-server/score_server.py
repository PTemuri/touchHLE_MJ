#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Score server for touchHLE_MJ.

Keeps leaderboards for games run in touchHLE_MJ. It needs Python 3.8 or later
and nothing else. See dev-docs/online.md for the protocol and for what it does
and does not protect against.

    python3 score_server.py --port 8787 --database scores.sqlite3

The same server for Cloudflare Workers is in the cloudflare directory. The two
keep the same tables and answer the same way; test_protocol.py checks either.
"""

import argparse
import datetime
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
MAX_ACHIEVEMENTS = 200
# The largest whole number that JavaScript, which the Workers server is
# written in, holds exactly.
MAX_INTEGER = 2**53 - 1
SCOPES = ("all", "week", "today")
ALL_TIME = "all"
BOARD_SEPARATOR = "\x1f"

# One row of `best` per player, leaderboard and period, holding that player's
# best score there. `best_order` keeps each leaderboard sorted, so listing the
# top of one reads only the rows listed. The row for the period "all" also
# carries what is needed to refuse repeated and too-frequent posts.
SCHEMA = """
CREATE TABLE IF NOT EXISTS players (
    id TEXT PRIMARY KEY,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    created REAL NOT NULL,
    address TEXT NOT NULL,
    last_sent REAL NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS players_address ON players (address, created);
CREATE TABLE IF NOT EXISTS boards (
    game TEXT NOT NULL,
    version TEXT NOT NULL,
    category TEXT NOT NULL,
    PRIMARY KEY (game, version, category)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS best (
    board TEXT NOT NULL,
    period TEXT NOT NULL,
    player TEXT NOT NULL,
    value INTEGER NOT NULL,
    context INTEGER NOT NULL,
    time REAL NOT NULL,
    last_sent REAL NOT NULL DEFAULT 0,
    last_time REAL NOT NULL DEFAULT 0,
    window_start REAL NOT NULL DEFAULT 0,
    window_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (board, period, player)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS best_order ON best (board, period, value DESC, time, player, context);
CREATE INDEX IF NOT EXISTS best_player ON best (player);
CREATE TABLE IF NOT EXISTS achievements (
    player TEXT NOT NULL,
    game TEXT NOT NULL,
    version TEXT NOT NULL,
    achievement TEXT NOT NULL,
    percent INTEGER NOT NULL,
    time REAL NOT NULL,
    last_sent REAL NOT NULL,
    PRIMARY KEY (player, game, version, achievement)
) WITHOUT ROWID;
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
    if (
        not isinstance(value, str)
        or not value
        or len(value) > MAX_ID_LENGTH
        or re.search(r"[\x00-\x1f\x7f]", value)
    ):
        raise Refused(400, f"{field} is missing, too long or has control characters")
    return value


def integer_field(body, field, minimum, maximum):
    value = body.get(field, 0)
    if isinstance(value, bool) or not isinstance(value, int) or not minimum <= value <= maximum:
        raise Refused(400, f"{field} is not a whole number in range")
    return value


def week_of(when):
    """The ISO week of a time, in UTC, as text that sorts by date."""
    year, week, _ = datetime.datetime.fromtimestamp(when, datetime.timezone.utc).isocalendar()
    return f"{year}-W{week:02d}"


def period_of(scope, when):
    if scope not in SCOPES:
        raise Refused(400, "scope must be all, week or today")
    return ALL_TIME if scope == "all" else week_of(when)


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
                "INSERT INTO players (id, key, name, created, address) VALUES (?, ?, ?, ?, ?)",
                (player, key, name, now, address),
            )
        return {"player_id": player, "key": key, "name": name}

    def signed_body(self, raw, player, signature):
        """Parse a request body after checking who signed it and when.
        Returns the body and the time the player's last request was sent."""
        row = self.database.execute(
            "SELECT key, last_sent FROM players WHERE id = ?", (player,)
        ).fetchone()
        if row is None:
            raise Refused(401, "unknown player")
        expected = hmac.new(bytes.fromhex(row[0]), raw, hashlib.sha256).hexdigest()
        if not hmac.compare_digest(expected, signature.lower()):
            raise Refused(401, "bad signature")
        body = json.loads(raw)
        if not isinstance(body, dict):
            raise Refused(400, "the body must be a JSON object")
        sent = body.get("sent")
        if isinstance(sent, bool) or not isinstance(sent, (int, float)):
            raise Refused(400, "sent is missing")
        if abs(time.time() - sent) > self.limits.clock_tolerance:
            raise Refused(400, "the request is too old or the clocks disagree")
        return body, row[1]

    def account_request(self, raw, player, signature):
        """A signed request about the player's account. Each must have been
        sent later than the one before, so a captured one cannot be reused."""
        body, last_sent = self.signed_body(raw, player, signature)
        if body["sent"] <= last_sent:
            raise Refused(409, "this request was already received")
        return body

    def rename(self, raw, player, signature):
        body = self.account_request(raw, player, signature)
        name = clean_name(body.get("name"))
        with self.database:
            self.database.execute(
                "UPDATE players SET name = ?, last_sent = ? WHERE id = ?",
                (name, body["sent"], player),
            )
        return {"name": name}

    def forget(self, raw, player, signature):
        self.account_request(raw, player, signature)
        self.forget_by_operator(player)
        return {"forgotten": True}

    def forget_by_operator(self, player):
        """Delete a player and their scores. Returns whether there was one."""
        with self.database:
            self.database.execute("DELETE FROM best WHERE player = ?", (player,))
            self.database.execute("DELETE FROM achievements WHERE player = ?", (player,))
            return self.database.execute("DELETE FROM players WHERE id = ?", (player,)).rowcount > 0

    def prune(self, weeks_to_keep):
        """Delete the weekly leaderboards older than so many weeks."""
        oldest = week_of(time.time() - weeks_to_keep * 7 * 24 * 3600)
        with self.database:
            return self.database.execute(
                "DELETE FROM best WHERE period <> ? AND period < ?", (ALL_TIME, oldest)
            ).rowcount

    def submit(self, raw, player, signature):
        body, _ = self.signed_body(raw, player, signature)
        game = text_field(body, "game")
        version = text_field(body, "version")
        category = text_field(body, "category")
        value = integer_field(body, "value", 0, min(MAX_INTEGER, self.limits.max_score))
        context = integer_field(body, "context", 0, MAX_INTEGER)
        sent = body["sent"]
        now = time.time()
        board = BOARD_SEPARATOR.join((game, version, category))
        week = week_of(now)
        limits = self.limits

        with self.database:
            all_time = self.database.execute(
                "SELECT value, last_sent, last_time, window_start, window_count FROM best"
                " WHERE board = ? AND period = ? AND player = ?",
                (board, ALL_TIME, player),
            ).fetchone()
            this_week = self.database.execute(
                "SELECT value FROM best WHERE board = ? AND period = ? AND player = ?",
                (board, week, player),
            ).fetchone()

            window_start, window_count = now, 0
            if all_time is not None:
                best, last_sent, last_time, window_start, window_count = all_time
                if sent <= last_sent:
                    raise Refused(409, "this request was already received")
                if now - last_time < limits.min_seconds_between_scores:
                    raise Refused(429, "scores are arriving faster than rounds can be played")
                if now - window_start >= 3600:
                    window_start, window_count = now, 0
                if window_count >= limits.scores_per_hour:
                    raise Refused(429, "too many scores this hour")
            window_count += 1

            is_best = all_time is None or value > all_time[0]
            if all_time is None:
                self.database.execute(
                    "INSERT OR IGNORE INTO boards (game, version, category) VALUES (?, ?, ?)",
                    (game, version, category),
                )
                self.database.execute(
                    "INSERT INTO best (board, period, player, value, context, time, last_sent,"
                    " last_time, window_start, window_count) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    (board, ALL_TIME, player, value, context, now, sent, now, window_start, 1),
                )
            elif is_best:
                self.database.execute(
                    "UPDATE best SET value = ?, context = ?, time = ?, last_sent = ?, last_time = ?,"
                    " window_start = ?, window_count = ?"
                    " WHERE board = ? AND period = ? AND player = ? AND last_sent < ?",
                    (value, context, now, sent, now, window_start, window_count)
                    + (board, ALL_TIME, player, sent),
                )
            else:
                self.database.execute(
                    "UPDATE best SET last_sent = ?, last_time = ?, window_start = ?,"
                    " window_count = ?"
                    " WHERE board = ? AND period = ? AND player = ? AND last_sent < ?",
                    (sent, now, window_start, window_count, board, ALL_TIME, player, sent),
                )

            if this_week is None:
                self.database.execute(
                    "INSERT OR IGNORE INTO best (board, period, player, value, context, time)"
                    " VALUES (?, ?, ?, ?, ?, ?)",
                    (board, week, player, value, context, now),
                )
            elif value > this_week[0]:
                self.database.execute(
                    "UPDATE best SET value = ?, context = ?, time = ?"
                    " WHERE board = ? AND period = ? AND player = ? AND value < ?",
                    (value, context, now, board, week, player, value),
                )
        return {"accepted": True, "best": is_best}

    def submit_achievement(self, raw, player, signature):
        """Keep the highest percentage a player has reached on an
        achievement."""
        body, _ = self.signed_body(raw, player, signature)
        game = text_field(body, "game")
        version = text_field(body, "version")
        achievement = text_field(body, "achievement")
        percent = integer_field(body, "percent", 0, 100)
        sent = body["sent"]
        now = time.time()
        key = (player, game, version, achievement)
        with self.database:
            row = self.database.execute(
                "SELECT percent, last_sent FROM achievements"
                " WHERE player = ? AND game = ? AND version = ? AND achievement = ?",
                key,
            ).fetchone()
            if row is None:
                count = self.database.execute(
                    "SELECT COUNT(*) FROM achievements WHERE player = ? AND game = ? AND version = ?",
                    key[:3],
                ).fetchone()[0]
                if count >= MAX_ACHIEVEMENTS:
                    raise Refused(429, "too many achievements in this game")
                self.database.execute(
                    "INSERT INTO achievements (player, game, version, achievement, percent, time,"
                    " last_sent) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    key + (percent, now, sent),
                )
                return {"accepted": True, "percent": percent}
            if sent <= row[1]:
                raise Refused(409, "this request was already received")
            if percent > row[0]:
                self.database.execute(
                    "UPDATE achievements SET percent = ?, time = ?, last_sent = ?"
                    " WHERE player = ? AND game = ? AND version = ? AND achievement = ?",
                    (percent, now, sent) + key,
                )
            else:
                self.database.execute(
                    "UPDATE achievements SET last_sent = ?"
                    " WHERE player = ? AND game = ? AND version = ? AND achievement = ?",
                    (sent,) + key,
                )
        return {"accepted": True, "percent": max(percent, row[0])}

    def achievements(self, game, version, player):
        """A player's achievements in a game version."""
        rows = self.database.execute(
            "SELECT achievement, percent, time FROM achievements"
            " WHERE player = ? AND game = ? AND version = ? ORDER BY achievement",
            (player, game, version),
        ).fetchall()
        return [
            {"achievement": achievement, "percent": percent, "time": when}
            for achievement, percent, when in rows
        ]

    def boards(self, game, version):
        """The leaderboards of a game version that have scores."""
        rows = self.database.execute(
            "SELECT category FROM boards WHERE game = ? AND version = ? ORDER BY category",
            (game, version),
        ).fetchall()
        return [{"category": category} for (category,) in rows]

    def board(self, game, version, category, scope, limit, player):
        """The best scores of a leaderboard, and the asking player's own if
        it is not among them."""
        board = BOARD_SEPARATOR.join((game, version, category))
        period = period_of(scope, time.time())
        rows = self.database.execute(
            "SELECT best.player, players.name, best.value, best.context, best.time"
            " FROM best INDEXED BY best_order JOIN players ON players.id = best.player"
            " WHERE best.board = ? AND best.period = ?"
            " ORDER BY best.value DESC, best.time ASC LIMIT ?",
            (board, period, limit),
        ).fetchall()
        scores = [
            {
                "rank": rank,
                "player_id": row[0],
                "name": row[1],
                "value": row[2],
                "context": row[3],
                "time": row[4],
            }
            for rank, row in enumerate(rows, start=1)
        ]
        own = None
        if player and all(entry["player_id"] != player for entry in scores):
            row = self.database.execute(
                "SELECT value, context, time FROM best"
                " WHERE board = ? AND period = ? AND player = ?",
                (board, period, player),
            ).fetchone()
            if row is not None:
                own = {"player_id": player, "value": row[0], "context": row[1], "time": row[2]}
        return {"scores": scores, "own": own}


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
                return scores.board(
                    text_field(query, "game"),
                    text_field(query, "version"),
                    text_field(query, "category"),
                    query.get("scope", "all"),
                    limit,
                    query.get("player"),
                )

            self.handle_request(board)
        elif url.path == "/v1/boards":
            self.handle_request(
                lambda: {
                    "boards": scores.boards(text_field(query, "game"), text_field(query, "version"))
                }
            )
        elif url.path == "/v1/achievements":
            self.handle_request(
                lambda: {
                    "achievements": scores.achievements(
                        text_field(query, "game"),
                        text_field(query, "version"),
                        text_field(query, "player"),
                    )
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
        elif url.path == "/v1/achievements":
            self.handle_request(lambda: scores.submit_achievement(raw, player, signature))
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
    parser.add_argument("--max-score", type=int, default=MAX_INTEGER)
    parser.add_argument("--min-seconds-between-scores", type=float, default=5.0)
    parser.add_argument("--scores-per-hour", type=int, default=240)
    parser.add_argument("--registrations-per-hour", type=int, default=20)
    parser.add_argument("--clock-tolerance", type=float, default=600.0)
    parser.add_argument(
        "--forget",
        metavar="PLAYER_ID",
        help="delete this player, their scores and achievements from the database, then exit",
    )
    parser.add_argument(
        "--prune",
        metavar="WEEKS",
        type=int,
        help="delete weekly leaderboards older than this many weeks, then exit",
    )
    limits = parser.parse_args()

    if limits.forget:
        found = Scores(limits.database, limits).forget_by_operator(limits.forget)
        print("Deleted." if found else "There is no such player.")
        return
    if limits.prune is not None:
        print(f"Deleted {Scores(limits.database, limits).prune(limits.prune)} weekly scores.")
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
