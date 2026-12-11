/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.Activity
import android.content.Context
import android.os.Bundle
import android.util.TypedValue
import android.widget.ScrollView
import android.widget.TextView

object AppVersion {
    const val SOURCE_URL = "https://github.com/PTemuri/touchHLE_MJ"

    /** touchHLE_MJ's version, for example v0.3.0-mj1, without the branding. */
    val name: String = BuildConfig.VERSION_NAME.substringBefore(' ')

    /** The touchHLE release it is based on, for example 0.3.0. */
    val base: String = Regex("""^v(\d+\.\d+\.\d+)""").find(name)?.groupValues?.get(1) ?: "unknown"

    val code: Int = BuildConfig.VERSION_CODE
}

object Licences {
    init {
        AppBundle
    }

    @JvmStatic
    private external fun nativeText(): ByteArray

    private val bundledFiles = listOf(
        "touchHLE_dylibs/README.md",
        "touchHLE_dylibs/COPYING.libgcc",
        "touchHLE_dylibs/COPYING.libsqlite3",
        "touchHLE_dylibs/COPYING.libstdcxx",
        "touchHLE_dylibs/COPYING.libxml2",
        "touchHLE_dylibs/COPYING.libz",
        "touchHLE_fonts/README.md",
        "touchHLE_fonts/LICENSE.liberation",
        "touchHLE_fonts/LICENSE.noto",
    )

    fun text(context: Context): String {
        fun asset(name: String): String =
            context.assets.open(name).bufferedReader().use { it.readText() }
        val divider = "\n\n" + "=".repeat(40) + "\n\n"
        return buildString {
            append("touchHLE_MJ ${AppVersion.name}, based on touchHLE ${AppVersion.base}\n\n")
            append(
                "The source code of touchHLE and of touchHLE_MJ is licensed under the Mozilla " +
                    "Public License 2.0. This app as distributed is licensed under the GNU " +
                    "General Public License, version 3 or later. Both licences are at the end " +
                    "of this page. The source code is at ${AppVersion.SOURCE_URL}.\n\n" +
                    "The rest of this page lists the libraries and fonts the app contains, " +
                    "with their copyright notices and licences."
            )
            append(divider)
            append(String(nativeText()).trim())
            for (name in bundledFiles) {
                append(divider)
                append("$name\n\n")
                append(asset(name).trim())
            }
            append(divider)
            append(asset("LICENSE-MPL-2.0.txt").trim())
            append(divider)
            append(asset("COPYING-GPL-3.0.txt").trim())
            append("\n")
        }.let(::reflow)
    }

    /**
     * Joins the lines of each paragraph, which the texts wrap at 72 or 80
     * columns, so that they wrap to the width of the screen instead. A line
     * that starts a list item or is a separator stays on its own.
     */
    fun reflow(text: String): String {
        val ownLine = Regex("""^([-*•#]|\d+[.)] |\(?[a-z0-9]{1,3}\) |=+$|-{3,}$)""")
        val lines = text.lines()
        return buildString {
            for ((index, line) in lines.withIndex()) {
                val trimmed = line.trim()
                if (index > 0) {
                    val previous = lines[index - 1].trim()
                    val join = previous.isNotEmpty() && trimmed.isNotEmpty() &&
                        !ownLine.containsMatchIn(trimmed) && !ownLine.matches(previous)
                    if (join) {
                        append(' ')
                        append(trimmed)
                        continue
                    }
                    append('\n')
                }
                append(line.trimEnd())
            }
        }
    }
}

class LicencesActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = TextView(this).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setTextIsSelectable(true)
            val padding = (16 * resources.displayMetrics.density).toInt()
            setPadding(padding, padding, padding, padding)
            text = "Loading…"
        }
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(text)
        })
        title = "Licences"
        Thread {
            val content = Licences.text(this)
            runOnUiThread { text.text = content }
        }.start()
    }
}
