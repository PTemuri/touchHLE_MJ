/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.security.MessageDigest

class Game(val file: File, val summary: AppSummary, val icon: Bitmap?) {
    val key: String get() = file.name
}

class ImportResult(val added: List<String>, val problems: List<String>)

class Library(private val context: Context) {
    private val base: File = context.getExternalFilesDir(null)!!
    private val appsDir = File(base, "touchHLE_apps")
    private val sandboxDir = File(base, "touchHLE_sandbox")
    private val importDir = File(appsDir, ".importing")
    private val summaryCacheDir = File(context.cacheDir, "summaries")
    private val preferences: SharedPreferences =
        context.getSharedPreferences("library", Context.MODE_PRIVATE)

    fun games(): List<Game> {
        appsDir.mkdirs()
        val files = appsDir.listFiles { file -> isApp(file) } ?: emptyArray()
        return files.mapNotNull { file ->
            try {
                game(file)
            } catch (e: AppBundleException) {
                null
            }
        }.sortedWith(compareBy<Game>({ name(it).uppercase() }, { versionKey(it.summary.version) }))
    }

    private fun isApp(file: File): Boolean {
        val name = file.name.lowercase()
        return !name.startsWith(".") && (name.endsWith(".ipa") || name.endsWith(".app"))
    }

    private fun versionKey(version: String): String =
        version.split('.').joinToString(".") { it.padStart(8, '0') }

    private fun game(file: File): Game {
        val cacheFile = File(summaryCacheDir, digest("${file.name}|${file.length()}|${file.lastModified()}"))
        val summary = if (cacheFile.isFile) {
            AppBundle.parse(cacheFile.readBytes())
        } else {
            val summary = AppBundle.read(file)
            summaryCacheDir.mkdirs()
            cacheFile.writeBytes(
                "OK\n${summary.displayName}\n${summary.version}\n${summary.identifier}\n${summary.sandboxName}\n"
                    .toByteArray() + summary.iconPng
            )
            summary
        }
        val icon = if (summary.iconPng.isEmpty()) {
            null
        } else {
            BitmapFactory.decodeByteArray(summary.iconPng, 0, summary.iconPng.size)
        }
        return Game(file, summary, icon)
    }

    private fun digest(text: String): String =
        MessageDigest.getInstance("SHA-1").digest(text.toByteArray())
            .joinToString("") { "%02x".format(it) }

    fun name(game: Game): String =
        preferences.getString("name:${game.key}", null) ?: game.summary.displayName

    fun rename(game: Game, name: String) {
        val trimmed = name.trim()
        preferences.edit().apply {
            if (trimmed.isEmpty() || trimmed == game.summary.displayName) {
                remove("name:${game.key}")
            } else {
                putString("name:${game.key}", trimmed)
            }
        }.apply()
    }

    fun options(key: String): String = preferences.getString("options:$key", "") ?: ""

    var scoreServer: String
        get() = preferences.getString("score_server", "") ?: ""
        set(value) = preferences.edit().putString("score_server", value.trim()).apply()

    var playerName: String
        get() = preferences.getString("player_name", "") ?: ""
        set(value) = preferences.edit().putString("player_name", value.trim()).apply()

    /** Asks the score server to delete this install's player. Blocks. */
    fun forgetScoreServer(): Forgotten = ScoreServer.forget(scoreServer, base)

    private fun onlineOptions(): String {
        val server = scoreServer
        if (server.isEmpty()) {
            return ""
        }
        val name = playerName
        if (name.isEmpty()) {
            return "--score-server=$server"
        }
        val encodedName = java.net.URLEncoder.encode(name, "UTF-8").replace("+", "%20")
        return "--score-server=$server --player-name=$encodedName"
    }

    fun setOptions(key: String, options: String) {
        preferences.edit().putString("options:$key", options.trim()).apply()
    }

    fun lastPlayedMillis(game: Game): Long = preferences.getLong("played:${game.key}", 0)

    fun refreshShortcuts(games: List<Game>) {
        val recent = games.filter { lastPlayedMillis(it) > 0 }.sortedByDescending { lastPlayedMillis(it) }
        Shortcuts.refresh(context, games, recent)
    }

    fun hasSaveData(game: Game): Boolean = File(sandboxDir, game.summary.sandboxName).exists()

    fun resetSaveData(game: Game) {
        File(sandboxDir, game.summary.sandboxName).deleteRecursively()
    }

    fun remove(game: Game, withSaveData: Boolean) {
        game.file.deleteRecursively()
        if (withSaveData) {
            resetSaveData(game)
        }
        preferences.edit()
            .remove("name:${game.key}")
            .remove("options:${game.key}")
            .remove("played:${game.key}")
            .apply()
        Shortcuts.disable(context, game.key)
    }

    fun launch(key: String): Boolean {
        if (key.contains('/') || !File(appsDir, key).exists()) {
            return false
        }
        val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val emulatorProcess = "${context.packageName}:emulator"
        fun emulatorPid(): Int? =
            manager.runningAppProcesses?.firstOrNull { it.processName == emulatorProcess }?.pid
        emulatorPid()?.let { pid ->
            android.os.Process.killProcess(pid)
            var waits = 0
            while (emulatorPid() != null && waits < 20) {
                Thread.sleep(50)
                waits++
            }
        }
        preferences.edit().putLong("played:$key", System.currentTimeMillis()).apply()
        Thread { refreshShortcuts(games()) }.start()
        context.startActivity(
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
                .putExtra(MainActivity.EXTRA_APP, key)
                .putExtra(MainActivity.EXTRA_OPTIONS, "${onlineOptions()} ${options(key)}".trim())
        )
        return true
    }

    fun import(uris: List<Uri>): ImportResult {
        val added = ArrayList<String>()
        val problems = ArrayList<String>()
        val existing = games()
        importDir.deleteRecursively()
        importDir.mkdirs()
        for (uri in uris) {
            val sourceName = displayName(uri)
            val fileName = (if (sourceName.lowercase().endsWith(".ipa")) sourceName else "$sourceName.ipa")
                .replace(Regex("[/\\\\:*?\"<>|]"), "_")
                .trimStart('.')
            val staged = File(importDir, fileName)
            try {
                val input = context.contentResolver.openInputStream(uri)
                    ?: throw AppBundleException("the file could not be opened")
                input.use { source -> staged.outputStream().use { source.copyTo(it) } }
                val summary = AppBundle.read(staged)
                val label = "${summary.displayName} ${summary.version}".trim()
                val duplicate = existing.any {
                    it.summary.identifier == summary.identifier &&
                        it.summary.version == summary.version &&
                        it.file.length() == staged.length()
                }
                if (duplicate) {
                    problems.add("$label is already in the library")
                } else if (!staged.renameTo(unusedFile(fileName))) {
                    problems.add("$sourceName could not be saved")
                } else {
                    added.add(label)
                }
            } catch (e: AppBundleException) {
                problems.add("$sourceName is not an iPhone app (.ipa) that touchHLE can read")
            } catch (e: java.io.IOException) {
                problems.add("$sourceName could not be copied (${e.message})")
            } catch (e: SecurityException) {
                problems.add("$sourceName could not be opened")
            }
        }
        importDir.deleteRecursively()
        return ImportResult(added, problems)
    }

    private fun unusedFile(fileName: String): File {
        val stem = fileName.substring(0, fileName.length - 4)
        var candidate = File(appsDir, fileName)
        var number = 2
        while (candidate.exists()) {
            candidate = File(appsDir, "$stem ($number).ipa")
            number++
        }
        return candidate
    }

    private fun displayName(uri: Uri): String {
        if (uri.scheme == "content") {
            try {
                context.contentResolver.query(
                    uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null
                )?.use { cursor ->
                    if (cursor.moveToFirst() && !cursor.isNull(0)) {
                        return cursor.getString(0)
                    }
                }
            } catch (e: RuntimeException) {
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: "game.ipa"
    }
}
