/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import android.util.TypedValue
import android.widget.Button
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** Chooses the game versions a high-scores widget shows. */
class ScoresWidgetConfigureActivity : Activity() {
    private var id = AppWidgetManager.INVALID_APPWIDGET_ID

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        setResult(RESULT_CANCELED, result())
        if (id == AppWidgetManager.INVALID_APPWIDGET_ID) {
            finish()
            return
        }
        val padding = (20 * resources.displayMetrics.density).toInt()
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(padding, padding, padding, padding)
        }
        content.addView(TextView(this).apply {
            text = "Show the high scores of"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
        })
        val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        content.addView(list)
        val save = Button(this).apply { text = "Add"; isEnabled = false }
        content.addView(save)
        setContentView(ScrollView(this).apply { fitsSystemWindows = true; addView(content) })

        val library = Library(this)
        val chosen = ScoresWidgetSettings.chosen(this, id)
        Thread {
            val apps = Leaderboards.apps(library)
            runOnUiThread {
                if (apps.isEmpty()) {
                    list.addView(TextView(this).apply {
                        text = "No game in the library has a score server. Set one in Online first; the widget will show every game then."
                    })
                }
                val boxes = apps.map { app ->
                    CheckBox(this).apply {
                        text = "${app.name} ${app.version}"
                        isChecked = chosen.isEmpty() || app.key in chosen
                        list.addView(this)
                    }
                }
                save.isEnabled = true
                save.setOnClickListener {
                    val keys = apps.zip(boxes).filter { it.second.isChecked }.map { it.first.key }.toSet()
                    ScoresWidgetSettings.choose(this, id, if (keys.size == apps.size) emptySet() else keys)
                    ScoresWidget.update(this, AppWidgetManager.getInstance(this), id)
                    setResult(RESULT_OK, result())
                    finish()
                }
            }
        }.start()
    }

    private fun result(): Intent = Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
}
