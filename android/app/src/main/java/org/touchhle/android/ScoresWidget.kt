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
 * A home screen widget with high scores, one leaderboard at a time. The arrows
 * step through the leaderboards: launchers keep sideways swipes for turning
 * home screen pages, so a widget cannot have them.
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

    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        when (intent.action) {
            ACTION_PREVIOUS, ACTION_NEXT -> {
                val count = ScoresWidgetSettings.count(context, id)
                if (count == 0) {
                    return
                }
                val step = if (intent.action == ACTION_NEXT) 1 else count - 1
                val shown = (ScoresWidgetSettings.shown(context, id) + step) % count
                ScoresWidgetSettings.show(context, id, shown)
                val views = RemoteViews(context.packageName, R.layout.widget_scores)
                views.setDisplayedChild(R.id.flipper, shown)
                AppWidgetManager.getInstance(context).partiallyUpdateAppWidget(id, views)
            }
            else -> super.onReceive(context, intent)
        }
    }

    companion object {
        private const val ACTION_PREVIOUS = "org.touchhle.android.action.SCORES_PREVIOUS"
        private const val ACTION_NEXT = "org.touchhle.android.action.SCORES_NEXT"

        private fun flags(): Int = PendingIntent.FLAG_UPDATE_CURRENT or
            (if (android.os.Build.VERSION.SDK_INT >= 23) PendingIntent.FLAG_IMMUTABLE else 0)

        private fun step(context: Context, id: Int, action: String): PendingIntent =
            PendingIntent.getBroadcast(
                context,
                id * 2 + if (action == ACTION_NEXT) 1 else 0,
                Intent(context, ScoresWidget::class.java)
                    .setAction(action)
                    .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id),
                flags(),
            )

        fun update(context: Context, manager: AppWidgetManager, id: Int) {
            val views = RemoteViews(context.packageName, R.layout.widget_scores)
            val service = Intent(context, ScoresWidgetService::class.java)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
            service.data = Uri.parse(service.toUri(Intent.URI_INTENT_SCHEME))
            @Suppress("DEPRECATION")
            views.setRemoteAdapter(R.id.flipper, service)
            views.setEmptyView(R.id.flipper, R.id.empty)
            if (Library(context).scoreServer.isEmpty()) {
                views.setTextViewText(R.id.empty, "Set a score server in Online in touchHLE_MJ to see high scores here.")
            }
            views.setOnClickPendingIntent(R.id.previous, step(context, id, ACTION_PREVIOUS))
            views.setOnClickPendingIntent(R.id.next, step(context, id, ACTION_NEXT))
            views.setOnClickPendingIntent(
                R.id.title,
                PendingIntent.getActivity(context, id, Intent(context, ScoresActivity::class.java), flags()),
            )
            views.setDisplayedChild(R.id.flipper, ScoresWidgetSettings.shown(context, id))
            manager.updateAppWidget(id, views)
            manager.notifyAppWidgetViewDataChanged(id, R.id.flipper)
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
        preferences(context).edit().remove("apps:$id").remove("count:$id").remove("shown:$id").apply()
    }

    /** How many leaderboards the widget had when it last loaded them. */
    fun count(context: Context, id: Int): Int = preferences(context).getInt("count:$id", 0)

    fun setCount(context: Context, id: Int, count: Int) {
        val shown = shown(context, id)
        preferences(context).edit()
            .putInt("count:$id", count)
            .putInt("shown:$id", if (shown < count) shown else 0)
            .apply()
    }

    /** Which leaderboard the widget shows. */
    fun shown(context: Context, id: Int): Int = preferences(context).getInt("shown:$id", 0)

    fun show(context: Context, id: Int, index: Int) {
        preferences(context).edit().putInt("shown:$id", index).apply()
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
            ScoresWidgetSettings.setCount(context, id, boards.size)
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
            return views
        }

        override fun getLoadingView(): RemoteViews? = null

        override fun getViewTypeCount(): Int = 1

        override fun getItemId(position: Int): Long = position.toLong()

        override fun hasStableIds(): Boolean = false
    }
}
