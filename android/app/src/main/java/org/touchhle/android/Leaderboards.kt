/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** One game version in the library, as the score server knows it. */
data class ScoredApp(val name: String, val identifier: String, val version: String, val server: String) {
    val key: String get() = "$identifier $version"
}

class ScoreEntry(val rank: Int, val name: String, val value: Long, val own: Boolean)

class Leaderboard(val app: ScoredApp, val category: String, val entries: List<ScoreEntry>, val own: ScoreEntry?)

class AchievementEntry(val identifier: String, val percent: Int)

/** Reads leaderboards from the score server, with the requests the games use. */
object Leaderboards {
    private const val TIMEOUT_MILLIS = 8000

    /**
     * The game versions in the library, each with the score server that applies
     * to it: its own if its Options set one, the one in Online otherwise.
     * Versions without a server are left out. Blocks: it reads the library.
     */
    fun apps(library: Library): List<ScoredApp> =
        library.games()
            .map { game ->
                val own = GameOptions.parse(library.options(game.key)).scoreServer.trim()
                ScoredApp(
                    game.summary.displayName,
                    game.summary.identifier,
                    game.summary.version,
                    own.ifEmpty { library.scoreServer },
                )
            }
            .filter { it.server.isNotEmpty() }
            .distinctBy { it.key }

    /** This install's player id on `server`, if it has registered there. */
    fun playerId(directory: File, server: String): String? =
        try {
            JSONObject(File(directory, "touchHLE_scores.json").readText())
                .optJSONObject(server)
                ?.optString("player_id")
                ?.takeIf { it.isNotEmpty() }
        } catch (e: Exception) {
            null
        }

    private fun get(server: String, path: String, query: Map<String, String>): JSONObject {
        val parameters = query.entries.joinToString("&") { (key, value) ->
            "${URLEncoder.encode(key, "UTF-8")}=${URLEncoder.encode(value, "UTF-8")}"
        }
        val connection = URL("${server.trimEnd('/')}$path?$parameters").openConnection() as HttpURLConnection
        connection.connectTimeout = TIMEOUT_MILLIS
        connection.readTimeout = TIMEOUT_MILLIS
        try {
            val status = connection.responseCode
            val body = (if (status < 400) connection.inputStream else connection.errorStream)
                ?.bufferedReader()?.use { it.readText() } ?: ""
            if (status >= 400) {
                val error = runCatching { JSONObject(body).optString("error") }.getOrNull()
                throw ScoreServerException(error?.ifEmpty { null } ?: "the server answered $status")
            }
            return JSONObject(body)
        } finally {
            connection.disconnect()
        }
    }

    /** The leaderboards of `app`, best scores of all time. Blocks. */
    /** This install's achievements in an app version, best first; none if it has not registered. */
    fun achievements(app: ScoredApp, directory: File): List<AchievementEntry> {
        val player = playerId(directory, app.server) ?: return emptyList()
        val list = get(
            app.server,
            "/v1/achievements",
            mapOf("game" to app.identifier, "version" to app.version, "player" to player),
        ).getJSONArray("achievements")
        return (0 until list.length()).map {
            val achievement = list.getJSONObject(it)
            AchievementEntry(achievement.getString("achievement"), achievement.getInt("percent"))
        }.sortedByDescending { it.percent }
    }

    fun load(app: ScoredApp, directory: File, limit: Int = 10, scope: String = "all"): List<Leaderboard> {
        val boards = get(app.server, "/v1/boards", mapOf("game" to app.identifier, "version" to app.version))
            .getJSONArray("boards")
        val player = playerId(directory, app.server)
        return (0 until boards.length()).map { index ->
            val category = boards.getJSONObject(index).getString("category")
            val query = mutableMapOf(
                "game" to app.identifier,
                "version" to app.version,
                "category" to category,
                "scope" to scope,
                "limit" to limit.toString(),
            )
            if (player != null) {
                query["player"] = player
            }
            val reply = get(app.server, "/v1/scores", query)
            val scores = reply.getJSONArray("scores")
            val entries = (0 until scores.length()).map {
                val score = scores.getJSONObject(it)
                ScoreEntry(
                    score.getInt("rank"),
                    score.getString("name"),
                    score.getLong("value"),
                    score.getString("player_id") == player,
                )
            }
            val own = reply.optJSONObject("own")?.let {
                ScoreEntry(0, it.getString("name"), it.getLong("value"), true)
            }
            Leaderboard(app, category, entries, own)
        }
    }
}
