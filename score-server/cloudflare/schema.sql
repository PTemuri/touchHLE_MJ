-- This Source Code Form is subject to the terms of the Mozilla Public
-- License, v. 2.0. If a copy of the MPL was not distributed with this
-- file, You can obtain one at https://mozilla.org/MPL/2.0/.

-- The tables of the touchHLE_MJ score server on Cloudflare D1. They are the
-- same as in ../score_server.py.
--
-- D1's free allowance is counted in rows read and written, so the tables
-- are laid out to touch few rows. `best` has one row per player, leaderboard
-- and period, holding that player's best score there. `best_order` keeps
-- each leaderboard sorted, so listing the top of one reads only the rows
-- listed. The row for the period "all" also carries what is needed to
-- refuse repeated and too-frequent posts, so a post that is not a new best
-- writes that one row and nothing else.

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

-- One row per player and achievement of a game version, with the highest
-- percentage reached and when.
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
