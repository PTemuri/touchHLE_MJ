/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.Activity
import android.graphics.Typeface
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.text.NumberFormat

/**
 * The leaderboards of every game version in the library, read from the score
 * server without starting a game.
 */
class ScoresActivity : Activity() {
    private lateinit var library: Library
    private lateinit var content: LinearLayout
    private lateinit var weekly: Button
    private var scope = "all"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        library = Library(this)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
            background = ScoresBackground()
        }
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(20), dp(12), dp(12), dp(8))
        }
        header.addView(
            text("High scores", 24f, bold = true),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        weekly = Button(this).apply {
            setOnClickListener {
                scope = if (scope == "all") "week" else "all"
                load()
            }
        }
        header.addView(weekly)
        root.addView(header)
        content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), 0, dp(16), dp(24))
        }
        root.addView(
            ScrollView(this).apply { addView(content) },
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f),
        )
        setContentView(root)
        load()
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun text(value: String, size: Float, bold: Boolean = false, alpha: Int = 0xFF): TextView =
        TextView(this).apply {
            text = value
            setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
            setTextColor((alpha shl 24) or 0xFFFFFF)
            if (bold) {
                typeface = Typeface.DEFAULT_BOLD
            }
        }

    private fun message(value: String) {
        content.removeAllViews()
        content.addView(text(value, 16f).apply { setPadding(0, dp(24), 0, 0) })
    }

    private fun load() {
        weekly.text = if (scope == "all") "This week" else "All time"
        message("Loading…")
        val directory = getExternalFilesDir(null)!!
        Thread {
            val apps = Leaderboards.apps(library)
            val results = apps.map { app ->
                app to runCatching {
                    Leaderboards.load(app, directory, scope = scope) to Leaderboards.achievements(app, directory)
                }
            }
            runOnUiThread { show(apps.isEmpty(), results) }
        }.start()
    }

    private fun show(
        noServer: Boolean,
        results: List<Pair<ScoredApp, Result<Pair<List<Leaderboard>, List<AchievementEntry>>>>>,
    ) {
        if (isFinishing || isDestroyed) {
            return
        }
        if (noServer) {
            message("No score server is set. Set one in Online on the library screen, or in a game's Options.")
            return
        }
        content.removeAllViews()
        for ((app, result) in results) {
            content.addView(
                text("${app.name} ${app.version}", 20f, bold = true).apply { setPadding(0, dp(20), 0, dp(4)) }
            )
            val (boards, achievements) = result.getOrElse {
                content.addView(text("The server could not be reached: ${it.message}", 14f, alpha = 0xCC))
                continue
            }
            if (boards.isEmpty()) {
                content.addView(text("No scores yet.", 14f, alpha = 0xCC))
            }
            for (board in boards) {
                content.addView(boardView(board))
            }
            if (achievements.isNotEmpty()) {
                content.addView(achievementsView(achievements))
            }
        }
    }

    private fun achievementsView(achievements: List<AchievementEntry>): View = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, dp(8), 0, dp(4))
        val unlocked = achievements.count { it.percent >= 100 }
        addView(text("Your achievements: $unlocked unlocked", 15f, bold = true, alpha = 0xDD))
        for (achievement in achievements) {
            addView(LinearLayout(this@ScoresActivity).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(dp(8), dp(3), dp(8), dp(3))
                addView(
                    text(achievementName(achievement.identifier), 15f, bold = achievement.percent >= 100),
                    LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
                )
                addView(text(if (achievement.percent >= 100) "Unlocked" else "${achievement.percent}%", 15f))
            })
        }
    }

    private fun boardView(board: Leaderboard): View = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, dp(8), 0, dp(4))
        addView(text(boardName(board.app, board.category), 15f, bold = true, alpha = 0xDD))
        if (board.entries.isEmpty()) {
            addView(text(if (scope == "all") "No scores yet." else "No scores this week.", 14f, alpha = 0xAA))
        }
        for (entry in board.entries) {
            addView(row(entry.rank.toString(), entry))
        }
        board.own?.let { addView(row("…", it)) }
    }

    private fun row(rank: String, entry: ScoreEntry): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(dp(8), dp(3), dp(8), dp(3))
        if (entry.own) {
            setBackgroundColor(0x33FFE08A)
        }
        addView(text(rank, 15f), LinearLayout.LayoutParams(dp(40), ViewGroup.LayoutParams.WRAP_CONTENT))
        addView(
            text(entry.name, 15f, bold = entry.own),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        addView(text(NumberFormat.getIntegerInstance().format(entry.value), 15f, bold = entry.own))
    }

    companion object {
        /** An achievement's name for people: the last part of its identifier. */
        fun achievementName(identifier: String): String =
            identifier.substringAfterLast('.').ifEmpty { identifier }

        /**
         * A leaderboard's name for people: its Game Center category without the
         * game's identifier in front, for example "Casual height" for
         * "com.getsetgames.megajump.lb.casual.height".
         */
        fun boardName(app: ScoredApp, category: String): String {
            val name = category.removePrefix(app.identifier).trimStart('.', '_')
                .removePrefix("lb.").removePrefix("leaderboard.")
                .replace('_', ' ').replace('.', ' ').ifEmpty { category }
            return name.replaceFirstChar { it.uppercase() }
        }
    }
}
