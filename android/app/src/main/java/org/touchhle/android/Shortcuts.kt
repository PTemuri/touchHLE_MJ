/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.os.Build

object Shortcuts {
    private const val CANVAS = 432f
    private const val VISIBLE = 288f
    private const val BAND = 70f
    private const val TEXT_LEFT = 40f
    private const val TEXT_WIDTH = 132f
    private const val REMOVED = "This game was removed from the library"
    private const val OPTIONS_PREFIX = "options:"
    private const val RECENT_OPTIONS = 4

    fun supported(context: Context): Boolean =
        Build.VERSION.SDK_INT >= 26 &&
            context.getSystemService(ShortcutManager::class.java).isRequestPinShortcutSupported

    private fun info(context: Context, game: Game): ShortcutInfo {
        val name = game.summary.displayName
        return ShortcutInfo.Builder(context, game.key)
            .setShortLabel(name)
            .setLongLabel("$name ${game.summary.version}".trim())
            .setIcon(Icon.createWithAdaptiveBitmap(icon(context, game)))
            .setIntent(
                Intent(context, LaunchActivity::class.java)
                    .setAction(Intent.ACTION_VIEW)
                    .putExtra(MainActivity.EXTRA_APP, game.key)
            )
            .build()
    }

    private fun optionsInfo(context: Context, game: Game, rank: Int): ShortcutInfo {
        val version = game.summary.version
        return ShortcutInfo.Builder(context, OPTIONS_PREFIX + game.key)
            .setShortLabel("Options $version".trim())
            .setLongLabel("Options for ${game.summary.displayName} $version".trim())
            .setIcon(Icon.createWithAdaptiveBitmap(icon(context, game)))
            .setRank(rank)
            .setIntent(
                Intent(context, LibraryActivity::class.java)
                    .setAction(LibraryActivity.ACTION_OPTIONS)
                    .putExtra(MainActivity.EXTRA_APP, game.key)
            )
            .build()
    }

    fun pin(context: Context, game: Game): Boolean {
        if (Build.VERSION.SDK_INT < 26) {
            return false
        }
        return context.getSystemService(ShortcutManager::class.java)
            .requestPinShortcut(info(context, game), null)
    }

    /**
     * Brings the shortcuts up to date with the library: pinned ones of games
     * that are still there, and "Options for …" in the app icon's menu for the
     * builds in `recent`, most recent first.
     */
    fun refresh(context: Context, games: List<Game>, recent: List<Game>) {
        if (Build.VERSION.SDK_INT < 25) {
            return
        }
        val manager = context.getSystemService(ShortcutManager::class.java)
        manager.dynamicShortcuts = recent.take(RECENT_OPTIONS)
            .mapIndexed { rank, game -> optionsInfo(context, game, rank) }

        val byId = games.associateBy { it.key } + games.associateBy { OPTIONS_PREFIX + it.key }
        val pinned = manager.pinnedShortcuts.map { it.id }.toSet()
        val present = pinned.filter { it in byId }
        if (present.isNotEmpty()) {
            manager.updateShortcuts(
                present.map { id ->
                    val game = byId.getValue(id)
                    if (id.startsWith(OPTIONS_PREFIX)) optionsInfo(context, game, 0) else info(context, game)
                }
            )
            manager.enableShortcuts(present)
        }
        val missing = pinned - byId.keys
        if (missing.isNotEmpty()) {
            manager.disableShortcuts(missing.toList(), REMOVED)
        }
    }

    fun disable(context: Context, key: String) {
        if (Build.VERSION.SDK_INT >= 25) {
            context.getSystemService(ShortcutManager::class.java)
                .disableShortcuts(listOf(key, OPTIONS_PREFIX + key), REMOVED)
        }
    }

    fun icon(context: Context, game: Game): Bitmap {
        val source = game.icon
            ?: BitmapFactory.decodeResource(context.resources, BuildConfig.APP_ICON)
        val bitmap = Bitmap.createBitmap(CANVAS.toInt(), CANVAS.toInt(), Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val smooth = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
        val margin = (CANVAS - VISIBLE) / 2
        val bottom = CANVAS - margin
        canvas.drawBitmap(source, null, RectF(0f, 0f, CANVAS, CANVAS), smooth)
        canvas.drawBitmap(source, null, RectF(margin, margin, bottom, bottom), smooth)

        val version = game.summary.version
        if (version.isNotEmpty()) {
            val band = Paint().apply { color = 0xB8000000.toInt() }
            canvas.drawRect(0f, bottom - BAND, CANVAS, CANVAS, band)
            val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0xFFFFFFFF.toInt()
                typeface = Typeface.DEFAULT_BOLD
                textAlign = Paint.Align.LEFT
                textSize = 44f
            }
            while (text.measureText(version) > TEXT_WIDTH && text.textSize > 18f) {
                text.textSize -= 2f
            }
            val baseline = bottom - BAND / 2 - (text.ascent() + text.descent()) / 2
            canvas.drawText(version, margin + TEXT_LEFT, baseline, text)
        }
        return bitmap
    }
}
