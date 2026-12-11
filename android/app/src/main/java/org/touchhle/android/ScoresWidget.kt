/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import java.text.NumberFormat

/**
 * A home screen widget with high scores, one leaderboard at a time, as a stack
 * of cards. Swiping up or down brings the next card: launchers keep sideways
 * swipes for turning home screen pages, but let a stack have vertical ones.
 */
class ScoresWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) {
            update(context, manager, id)
        }
    }

    override fun onDeleted(context: Context, ids: IntArray) {
        for (id in ids) {
            ScoresWidgetSettings.forget(context, id)
        }
    }

    companion object {
        private fun flags(mutable: Boolean = false): Int = PendingIntent.FLAG_UPDATE_CURRENT or
            when {
                mutable && android.os.Build.VERSION.SDK_INT >= 31 -> PendingIntent.FLAG_MUTABLE
                !mutable && android.os.Build.VERSION.SDK_INT >= 23 -> PendingIntent.FLAG_IMMUTABLE
                else -> 0
            }

        fun update(context: Context, manager: AppWidgetManager, id: Int) {
            val views = RemoteViews(context.packageName, R.layout.widget_scores)
            val service = Intent(context, ScoresWidgetService::class.java)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
            service.data = Uri.parse(service.toUri(Intent.URI_INTENT_SCHEME))
            @Suppress("DEPRECATION")
            views.setRemoteAdapter(R.id.stack, service)
            views.setEmptyView(R.id.stack, R.id.empty)
            if (Library(context).scoreServer.isEmpty()) {
                views.setTextViewText(R.id.empty, "Set a score server in Online in touchHLE_MJ to see high scores here.")
            }
            val scores = Intent(context, ScoresActivity::class.java)
            views.setOnClickPendingIntent(R.id.title, PendingIntent.getActivity(context, id, scores, flags()))
            views.setPendingIntentTemplate(
                R.id.stack,
                PendingIntent.getActivity(context, id, scores, flags(mutable = true)),
            )
            manager.updateAppWidget(id, views)
            manager.notifyAppWidgetViewDataChanged(id, R.id.stack)
        }

        /** Reload every widget's scores, for example after the settings changed. */
        fun refreshAll(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            for (id in manager.getAppWidgetIds(ComponentName(context, ScoresWidget::class.java))) {
                update(context, manager, id)
            }
        }
    }
}

/** Which game versions a widget shows. None chosen means all of them. */
object ScoresWidgetSettings {
    private fun preferences(context: Context) =
        context.getSharedPreferences("scores_widget", Context.MODE_PRIVATE)

    fun chosen(context: Context, id: Int): Set<String> =
        preferences(context).getStringSet("apps:$id", emptySet()) ?: emptySet()

    fun choose(context: Context, id: Int, keys: Set<String>) {
        preferences(context).edit().putStringSet("apps:$id", keys).apply()
    }

    fun forget(context: Context, id: Int) {
        preferences(context).edit().remove("apps:$id").apply()
    }
}

class ScoresWidgetService : RemoteViewsService() {
    override fun onGetViewFactory(intent: Intent): RemoteViewsFactory {
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        return Factory(applicationContext, id)
    }

    private class Factory(private val context: Context, private val id: Int) : RemoteViewsFactory {
        private var boards: List<Leaderboard> = emptyList()

        override fun onCreate() {}

        override fun onDestroy() {}

        override fun onDataSetChanged() {
            val chosen = ScoresWidgetSettings.chosen(context, id)
            val directory = context.getExternalFilesDir(null) ?: return
            val apps = Leaderboards.apps(Library(context))
                .filter { chosen.isEmpty() || it.key in chosen }
            boards = apps.flatMap { app ->
                runCatching { Leaderboards.load(app, directory, limit = 5) }.getOrDefault(emptyList())
            }
        }

        override fun getCount(): Int = boards.size

        override fun getViewAt(position: Int): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_scores_card)
            val board = boards.getOrNull(position) ?: return views
            views.setTextViewText(R.id.card_title, "${board.app.name} ${board.app.version}")
            views.setTextViewText(R.id.card_board, ScoresActivity.boardName(board.app, board.category))
            val format = NumberFormat.getIntegerInstance()
            val lines = board.entries.map { entry ->
                val name = entry.name.take(14).padEnd(14)
                val mark = if (entry.own) "▸" else " "
                "$mark${entry.rank.toString().padStart(2)} $name ${format.format(entry.value).padStart(9)}"
            }
            views.setTextViewText(
                R.id.card_scores,
                if (lines.isEmpty()) "No scores yet." else lines.joinToString("\n"),
            )
            views.setOnClickFillInIntent(R.id.card, Intent())
            return views
        }

        override fun getLoadingView(): RemoteViews? = null

        override fun getViewTypeCount(): Int = 1

        override fun getItemId(position: Int): Long = position.toLong()

        override fun hasStableIds(): Boolean = false
    }
}
