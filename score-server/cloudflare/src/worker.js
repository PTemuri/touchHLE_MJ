/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

// The touchHLE_MJ score server for Cloudflare Workers with a D1 database.
// It keeps the same tables and answers the same way as ../../score_server.py;
// ../../test_protocol.py checks either. dev-docs/online.md has the protocol.
//
// Every reply says how many database rows the request read and wrote, in the
// X-Rows-Read and X-Rows-Written headers, because those are what D1's free
// allowance is counted in.

const PROTOCOL = 1;
const MAX_BODY_BYTES = 4096;
const MAX_NAME_LENGTH = 20;
const MAX_ID_LENGTH = 120;
const MAX_SCORES_PER_REQUEST = 100;
const MAX_ACHIEVEMENTS = 200;
const SCOPES = ["all", "week", "today"];
const ALL_TIME = "all";
const BOARD_SEPARATOR = "\x1f";
const CONTROL_CHARACTERS = /[\x00-\x1f\x7f]/;

class Refused extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

// D1, with the rows each query read and wrote added up.
class Database {
  constructor(d1) {
    this.d1 = d1;
    this.rowsRead = 0;
    this.rowsWritten = 0;
  }

  count(meta) {
    this.rowsRead += meta?.rows_read ?? 0;
    this.rowsWritten += meta?.rows_written ?? 0;
  }

  async all(sql, ...values) {
    const result = await this.d1.prepare(sql).bind(...values).all();
    this.count(result.meta);
    return result.results;
  }

  async first(sql, ...values) {
    return (await this.all(sql, ...values))[0] ?? null;
  }

  // Run statements, each an array of SQL and its values, as one transaction.
  // Returns how many rows each changed.
  async batch(statements) {
    const results = await this.d1.batch(
      statements.map(([sql, ...values]) => this.d1.prepare(sql).bind(...values)),
    );
    return results.map((result) => {
      this.count(result.meta);
      return result.meta?.changes ?? 0;
    });
  }
}

function limits(env) {
  const number = (name, fallback) => {
    const value = Number(env[name]);
    return Number.isFinite(value) ? value : fallback;
  };
  return {
    maxScore: Math.min(number("MAX_SCORE", Number.MAX_SAFE_INTEGER), Number.MAX_SAFE_INTEGER),
    minSecondsBetweenScores: number("MIN_SECONDS_BETWEEN_SCORES", 5),
    scoresPerHour: number("SCORES_PER_HOUR", 240),
    registrationsPerHour: number("REGISTRATIONS_PER_HOUR", 20),
    clockTolerance: number("CLOCK_TOLERANCE", 600),
    weeksToKeep: number("WEEKS_TO_KEEP", 12),
  };
}

function cleanName(name) {
  if (typeof name !== "string") {
    throw new Refused(400, "name must be text");
  }
  const cleaned = Array.from(name.replace(new RegExp(CONTROL_CHARACTERS, "g"), "").trim())
    .slice(0, MAX_NAME_LENGTH)
    .join("");
  if (cleaned === "") {
    throw new Refused(400, "name is empty");
  }
  return cleaned;
}

function textField(fields, field) {
  const value = fields[field];
  if (
    typeof value !== "string" ||
    value === "" ||
    value.length > MAX_ID_LENGTH ||
    CONTROL_CHARACTERS.test(value)
  ) {
    throw new Refused(400, `${field} is missing, too long or has control characters`);
  }
  return value;
}

function integerField(fields, field, minimum, maximum) {
  const value = fields[field] ?? 0;
  if (!Number.isSafeInteger(value) || value < minimum || value > maximum) {
    throw new Refused(400, `${field} is not a whole number in range`);
  }
  return value;
}

// The ISO week of a time, in UTC, as text that sorts by date.
export function weekOf(seconds) {
  const date = new Date(seconds * 1000);
  const daysSinceMonday = (date.getUTCDay() + 6) % 7;
  const thursday = Date.UTC(
    date.getUTCFullYear(),
    date.getUTCMonth(),
    date.getUTCDate() - daysSinceMonday + 3,
  );
  const year = new Date(thursday).getUTCFullYear();
  const week = 1 + Math.floor((thursday - Date.UTC(year, 0, 1)) / (7 * 24 * 3600 * 1000));
  return `${year}-W${String(week).padStart(2, "0")}`;
}

function periodOf(scope, seconds) {
  if (!SCOPES.includes(scope)) {
    throw new Refused(400, "scope must be all, week or today");
  }
  return scope === "all" ? ALL_TIME : weekOf(seconds);
}

function hexToBytes(hex) {
  if (typeof hex !== "string" || hex.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(hex)) {
    return null;
  }
  const bytes = new Uint8Array(hex.length / 2);
  for (let index = 0; index < bytes.length; index++) {
    bytes[index] = parseInt(hex.slice(2 * index, 2 * index + 2), 16);
  }
  return bytes;
}

function randomHex(byteCount) {
  const bytes = crypto.getRandomValues(new Uint8Array(byteCount));
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function parseObject(raw) {
  let body;
  try {
    body = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(raw));
  } catch {
    throw new Refused(400, "the request could not be read");
  }
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    throw new Refused(400, "the body must be a JSON object");
  }
  return body;
}

// Parse a request body after checking who signed it and when. Returns the
// body and the time the player's last account request was sent.
async function signedBody(database, env, raw, player, signature) {
  const row = await database.first("SELECT key, last_sent FROM players WHERE id = ?", player);
  if (row === null) {
    throw new Refused(401, "unknown player");
  }
  const signatureBytes = hexToBytes(signature);
  const key = await crypto.subtle.importKey(
    "raw",
    hexToBytes(row.key),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["verify"],
  );
  if (
    signatureBytes === null ||
    signatureBytes.length !== 32 ||
    !(await crypto.subtle.verify("HMAC", key, signatureBytes, raw))
  ) {
    throw new Refused(401, "bad signature");
  }
  const body = parseObject(raw);
  if (typeof body.sent !== "number" || !Number.isFinite(body.sent)) {
    throw new Refused(400, "sent is missing");
  }
  if (Math.abs(Date.now() / 1000 - body.sent) > limits(env).clockTolerance) {
    throw new Refused(400, "the request is too old or the clocks disagree");
  }
  return { body, lastSent: row.last_sent };
}

// A signed request about the player's account. Each must have been sent
// later than the one before, so a captured one cannot be reused.
async function accountRequest(database, env, raw, player, signature) {
  const { body, lastSent } = await signedBody(database, env, raw, player, signature);
  if (body.sent <= lastSent) {
    throw new Refused(409, "this request was already received");
  }
  return body;
}

async function register(database, env, raw, address) {
  const name = cleanName(parseObject(raw).name);
  const now = Date.now() / 1000;
  const recent = await database.first(
    "SELECT COUNT(*) AS count FROM players WHERE address = ? AND created > ?",
    address,
    now - 3600,
  );
  if (recent.count >= limits(env).registrationsPerHour) {
    throw new Refused(429, "too many new players from this address");
  }
  const player = randomHex(8);
  const key = randomHex(32);
  await database.batch([
    [
      "INSERT INTO players (id, key, name, created, address) VALUES (?, ?, ?, ?, ?)",
      player,
      key,
      name,
      now,
      address,
    ],
  ]);
  return { player_id: player, key, name };
}

async function rename(database, env, raw, player, signature) {
  const body = await accountRequest(database, env, raw, player, signature);
  const name = cleanName(body.name);
  await database.batch([
    ["UPDATE players SET name = ?, last_sent = ? WHERE id = ?", name, body.sent, player],
  ]);
  return { name };
}

async function forget(database, env, raw, player, signature) {
  await accountRequest(database, env, raw, player, signature);
  await database.batch([
    ["DELETE FROM best WHERE player = ?", player],
    ["DELETE FROM achievements WHERE player = ?", player],
    ["DELETE FROM players WHERE id = ?", player],
  ]);
  return { forgotten: true };
}

async function submit(database, env, raw, player, signature) {
  const { body } = await signedBody(database, env, raw, player, signature);
  const limit = limits(env);
  const game = textField(body, "game");
  const version = textField(body, "version");
  const category = textField(body, "category");
  const value = integerField(body, "value", 0, limit.maxScore);
  const context = integerField(body, "context", 0, Number.MAX_SAFE_INTEGER);
  const sent = body.sent;
  const now = Date.now() / 1000;
  const board = [game, version, category].join(BOARD_SEPARATOR);
  const week = weekOf(now);

  const own = await database.all(
    "SELECT period, value, last_sent, last_time, window_start, window_count FROM best" +
      " WHERE board = ? AND period IN (?, ?) AND player = ?",
    board,
    ALL_TIME,
    week,
    player,
  );
  const allTime = own.find((row) => row.period === ALL_TIME) ?? null;
  const thisWeek = own.find((row) => row.period === week) ?? null;

  let windowStart = now;
  let windowCount = 0;
  if (allTime !== null) {
    if (sent <= allTime.last_sent) {
      throw new Refused(409, "this request was already received");
    }
    if (now - allTime.last_time < limit.minSecondsBetweenScores) {
      throw new Refused(429, "scores are arriving faster than rounds can be played");
    }
    windowStart = allTime.window_start;
    windowCount = allTime.window_count;
    if (now - windowStart >= 3600) {
      windowStart = now;
      windowCount = 0;
    }
    if (windowCount >= limit.scoresPerHour) {
      throw new Refused(429, "too many scores this hour");
    }
  }
  windowCount += 1;

  const isBest = allTime === null || value > allTime.value;
  const statements = [];
  if (allTime === null) {
    // The first statement decides whether the request is accepted: its
    // changes are checked below.
    statements.push([
      "INSERT OR IGNORE INTO best (board, period, player, value, context, time, last_sent," +
        " last_time, window_start, window_count) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
      ...[board, ALL_TIME, player, value, context, now, sent, now, windowStart, windowCount],
    ]);
    statements.push([
      "INSERT OR IGNORE INTO boards (game, version, category) VALUES (?, ?, ?)",
      game,
      version,
      category,
    ]);
  } else if (isBest) {
    statements.push([
      "UPDATE best SET value = ?, context = ?, time = ?, last_sent = ?, last_time = ?," +
        " window_start = ?, window_count = ?" +
        " WHERE board = ? AND period = ? AND player = ? AND last_sent < ?",
      ...[value, context, now, sent, now, windowStart, windowCount],
      ...[board, ALL_TIME, player, sent],
    ]);
  } else {
    statements.push([
      "UPDATE best SET last_sent = ?, last_time = ?, window_start = ?, window_count = ?" +
        " WHERE board = ? AND period = ? AND player = ? AND last_sent < ?",
      ...[sent, now, windowStart, windowCount, board, ALL_TIME, player, sent],
    ]);
  }
  if (thisWeek === null) {
    statements.push([
      "INSERT OR IGNORE INTO best (board, period, player, value, context, time)" +
        " VALUES (?, ?, ?, ?, ?, ?)",
      ...[board, week, player, value, context, now],
    ]);
  } else if (value > thisWeek.value) {
    statements.push([
      "UPDATE best SET value = ?, context = ?, time = ?" +
        " WHERE board = ? AND period = ? AND player = ? AND value < ?",
      ...[value, context, now, board, week, player, value],
    ]);
  }

  const [accepted] = await database.batch(statements);
  if (accepted === 0) {
    throw new Refused(409, "this request was already received");
  }
  return { accepted: true, best: isBest };
}

// Keep the highest percentage a player has reached on an achievement.
async function submitAchievement(database, env, raw, player, signature) {
  const { body } = await signedBody(database, env, raw, player, signature);
  const game = textField(body, "game");
  const version = textField(body, "version");
  const achievement = textField(body, "achievement");
  const percent = integerField(body, "percent", 0, 100);
  const sent = body.sent;
  const now = Date.now() / 1000;
  const key = [player, game, version, achievement];
  const where = "WHERE player = ? AND game = ? AND version = ? AND achievement = ?";

  const row = await database.first(
    `SELECT percent, last_sent FROM achievements ${where}`,
    ...key,
  );
  if (row === null) {
    const existing = await database.first(
      "SELECT COUNT(*) AS count FROM achievements WHERE player = ? AND game = ? AND version = ?",
      player,
      game,
      version,
    );
    if (existing.count >= MAX_ACHIEVEMENTS) {
      throw new Refused(429, "too many achievements in this game");
    }
    const [inserted] = await database.batch([
      [
        "INSERT OR IGNORE INTO achievements" +
          " (player, game, version, achievement, percent, time, last_sent)" +
          " VALUES (?, ?, ?, ?, ?, ?, ?)",
        ...key,
        percent,
        now,
        sent,
      ],
    ]);
    if (inserted === 0) {
      throw new Refused(409, "this request was already received");
    }
    return { accepted: true, percent };
  }
  if (sent <= row.last_sent) {
    throw new Refused(409, "this request was already received");
  }
  const statement =
    percent > row.percent
      ? [
          `UPDATE achievements SET percent = ?, time = ?, last_sent = ? ${where} AND last_sent < ?`,
          percent,
          now,
          sent,
          ...key,
          sent,
        ]
      : [`UPDATE achievements SET last_sent = ? ${where} AND last_sent < ?`, sent, ...key, sent];
  const [updated] = await database.batch([statement]);
  if (updated === 0) {
    throw new Refused(409, "this request was already received");
  }
  return { accepted: true, percent: Math.max(percent, row.percent) };
}

// A player's achievements in a game version.
async function listAchievements(database, query) {
  const rows = await database.all(
    "SELECT achievement, percent, time FROM achievements" +
      " WHERE player = ? AND game = ? AND version = ? ORDER BY achievement",
    textField(query, "player"),
    textField(query, "game"),
    textField(query, "version"),
  );
  return {
    achievements: rows.map((row) => ({
      achievement: row.achievement,
      percent: row.percent,
      time: row.time,
    })),
  };
}

async function listBoards(database, query) {
  const rows = await database.all(
    "SELECT category FROM boards WHERE game = ? AND version = ? ORDER BY category",
    textField(query, "game"),
    textField(query, "version"),
  );
  return { boards: rows.map((row) => ({ category: row.category })) };
}

// The best scores of a leaderboard, and the asking player's own if it is not
// among them.
async function listScores(database, query) {
  const board = [
    textField(query, "game"),
    textField(query, "version"),
    textField(query, "category"),
  ].join(BOARD_SEPARATOR);
  const period = periodOf(query.scope ?? "all", Date.now() / 1000);
  const wanted = Number.parseInt(query.limit ?? "25", 10);
  if (!Number.isFinite(wanted)) {
    throw new Refused(400, "the request could not be read");
  }
  const limit = Math.max(1, Math.min(MAX_SCORES_PER_REQUEST, wanted));

  const rows = await database.all(
    "SELECT best.player, players.name, best.value, best.context, best.time" +
      " FROM best INDEXED BY best_order JOIN players ON players.id = best.player" +
      " WHERE best.board = ? AND best.period = ?" +
      " ORDER BY best.value DESC, best.time ASC LIMIT ?",
    board,
    period,
    limit,
  );
  const scores = rows.map((row, index) => ({
    rank: index + 1,
    player_id: row.player,
    name: row.name,
    value: row.value,
    context: row.context,
    time: row.time,
  }));

  let own = null;
  const player = query.player;
  if (player && scores.every((entry) => entry.player_id !== player)) {
    const row = await database.first(
      "SELECT value, context, time FROM best WHERE board = ? AND period = ? AND player = ?",
      board,
      period,
      player,
    );
    if (row !== null) {
      own = { player_id: player, value: row.value, context: row.context, time: row.time };
    }
  }
  return { scores, own };
}

async function answer(request, env, database) {
  const url = new URL(request.url);
  const query = Object.fromEntries(url.searchParams);
  if (request.method === "GET") {
    switch (url.pathname) {
      case "/v1/health":
        return { ok: true, service: "touchHLE_MJ score server", protocol: PROTOCOL };
      case "/v1/scores":
        return listScores(database, query);
      case "/v1/boards":
        return listBoards(database, query);
      case "/v1/achievements":
        return listAchievements(database, query);
    }
  } else if (request.method === "POST") {
    if (Number(request.headers.get("Content-Length") ?? 0) > MAX_BODY_BYTES) {
      throw new Refused(413, "the request is too large");
    }
    const raw = new Uint8Array(await request.arrayBuffer());
    if (raw.length > MAX_BODY_BYTES) {
      throw new Refused(413, "the request is too large");
    }
    const player = request.headers.get("X-Player") ?? "";
    const signature = request.headers.get("X-Signature") ?? "";
    switch (url.pathname) {
      case "/v1/players":
        return register(database, env, raw, request.headers.get("CF-Connecting-IP") ?? "unknown");
      case "/v1/players/name":
        return rename(database, env, raw, player, signature);
      case "/v1/players/forget":
        return forget(database, env, raw, player, signature);
      case "/v1/scores":
        return submit(database, env, raw, player, signature);
      case "/v1/achievements":
        return submitAchievement(database, env, raw, player, signature);
    }
  }
  throw new Refused(404, "no such address");
}

export default {
  async fetch(request, env) {
    const database = new Database(env.DB);
    let status = 200;
    let body;
    try {
      body = await answer(request, env, database);
    } catch (error) {
      if (!(error instanceof Refused)) {
        console.error(error);
      }
      status = error instanceof Refused ? error.status : 503;
      body = {
        error: error instanceof Refused ? error.message : "the score server is out of service",
      };
    }
    return new Response(JSON.stringify(body), {
      status,
      headers: {
        "Content-Type": "application/json",
        "X-Rows-Read": String(database.rowsRead),
        "X-Rows-Written": String(database.rowsWritten),
      },
    });
  },

  // Delete the weekly leaderboards older than WEEKS_TO_KEEP weeks.
  async scheduled(controller, env) {
    const oldest = weekOf(Date.now() / 1000 - limits(env).weeksToKeep * 7 * 24 * 3600);
    await env.DB.prepare("DELETE FROM best WHERE period <> ? AND period < ?")
      .bind(ALL_TIME, oldest)
      .run();
  },
};
