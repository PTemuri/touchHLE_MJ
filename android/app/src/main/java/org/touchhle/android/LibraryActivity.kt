/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ComponentName
import android.content.Intent
import android.graphics.Outline
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.text.InputType
import android.text.TextUtils
import android.text.format.DateUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewOutlineProvider
import android.view.WindowManager
import android.widget.ArrayAdapter
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.PopupMenu
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.TextView
import android.widget.Toast

class LibraryActivity : Activity() {
    private lateinit var library: Library
    private lateinit var emptyText: TextView
    private lateinit var list: ListView
    private var games: List<Game> = emptyList()
    private var optionsRequested: String? = null
    private val adapter = GameAdapter()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        library = Library(this)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
        }

        // With large text the title and both buttons do not fit on one line.
        val stacked = resources.configuration.fontScale > 1.3f
        val header = LinearLayout(this).apply {
            orientation = if (stacked) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(20), dp(12), dp(12), dp(8))
        }
        header.addView(
            TextView(this).apply {
                text = "Games"
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 24f)
                typeface = Typeface.DEFAULT_BOLD
                setTextColor(themeColor(android.R.attr.textColorPrimary))
                setSingleLine(true)
            },
            if (stacked) {
                LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
                )
            } else {
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            }
        )
        val buttons = if (stacked) {
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.END
                header.addView(
                    this,
                    LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
                    )
                )
            }
        } else {
            header
        }
        buttons.addView(
            Button(this).apply {
                text = "Scores"
                setOnClickListener { startActivity(Intent(this@LibraryActivity, ScoresActivity::class.java)) }
            },
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { marginEnd = dp(8) }
        )
        buttons.addView(
            Button(this).apply {
                text = "Online"
                setOnClickListener { showOnline() }
            },
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { marginEnd = dp(8) }
        )
        buttons.addView(
            Button(this).apply {
                text = "Add game"
                setOnClickListener { pickFiles() }
            }
        )
        root.addView(header)

        list = ListView(this).apply {
            adapter = this@LibraryActivity.adapter
            divider = null
            setOnItemClickListener { _, _, position, _ -> play(games[position]) }
            setOnItemLongClickListener { _, view, position, _ ->
                showMenu(games[position], view)
                true
            }
        }
        root.addView(list, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        emptyText = TextView(this).apply {
            text = "No games yet.\n\nTap “Add game” and choose an .ipa file from any folder."
            gravity = Gravity.CENTER
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            setTextColor(themeColor(android.R.attr.textColorSecondary))
            setPadding(dp(32), 0, dp(32), 0)
            visibility = View.GONE
        }
        root.addView(emptyText, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        root.addView(
            TextView(this).apply {
                text = "touchHLE_MJ ${AppVersion.name} · About and licences"
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setTextColor(themeColor(android.R.attr.textColorSecondary))
                setPadding(dp(16), dp(10), dp(16), dp(12))
                setOnClickListener { showAbout() }
            }
        )

        setContentView(root)
        handleIncoming(intent)
    }

    override fun onResume() {
        super.onResume()
        reload()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncoming(intent)
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun themeColor(attribute: Int): Int {
        val attributes = obtainStyledAttributes(intArrayOf(attribute))
        val color = attributes.getColor(0, 0xFF888888.toInt())
        attributes.recycle()
        return color
    }

    private fun reload() {
        Thread {
            val loaded = library.games()
            library.refreshShortcuts(loaded)
            runOnUiThread {
                games = loaded
                adapter.notifyDataSetChanged()
                list.visibility = if (loaded.isEmpty()) View.GONE else View.VISIBLE
                emptyText.visibility = if (loaded.isEmpty()) View.VISIBLE else View.GONE
                optionsRequested?.let { key ->
                    optionsRequested = null
                    val game = loaded.find { it.key == key }
                    if (game != null) {
                        showOptions(game)
                    } else {
                        Toast.makeText(this, "This game is no longer in the library", Toast.LENGTH_LONG).show()
                    }
                }
            }
        }.start()
    }

    private fun label(game: Game): String = "${library.name(game)} ${game.summary.version}".trim()

    private fun play(game: Game) {
        if (!library.launch(game.key)) {
            reload()
        }
    }

    private fun pickFiles() {
        startActivityForResult(
            Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true),
            REQUEST_ADD
        )
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != REQUEST_ADD || resultCode != RESULT_OK || data == null) {
            return
        }
        val uris = ArrayList<Uri>()
        data.data?.let { uris.add(it) }
        data.clipData?.let { clip ->
            for (i in 0 until clip.itemCount) {
                clip.getItemAt(i).uri?.let { uris.add(it) }
            }
        }
        addGames(uris.distinct())
    }

    @Suppress("DEPRECATION")
    private fun handleIncoming(intent: Intent?) {
        if (intent?.action == ACTION_OPTIONS) {
            optionsRequested = intent.getStringExtra(MainActivity.EXTRA_APP)
            setIntent(Intent(this, LibraryActivity::class.java))
            return
        }
        val uris = when (intent?.action) {
            Intent.ACTION_VIEW -> listOfNotNull(intent.data)
            Intent.ACTION_SEND -> listOfNotNull(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))
            Intent.ACTION_SEND_MULTIPLE ->
                intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM) ?: emptyList()
            else -> emptyList()
        }
        if (uris.isNotEmpty()) {
            setIntent(Intent(this, LibraryActivity::class.java))
            addGames(uris)
        }
    }

    private fun addGames(uris: List<Uri>) {
        if (uris.isEmpty()) {
            return
        }
        val progress = AlertDialog.Builder(this)
            .setMessage("Adding to the library…")
            .setCancelable(false)
            .show()
        Thread {
            val result = library.import(uris)
            runOnUiThread {
                if (!isFinishing && !isDestroyed) {
                    progress.dismiss()
                    reload()
                    if (result.problems.isEmpty()) {
                        Toast.makeText(this, "Added ${result.added.joinToString(", ")}", Toast.LENGTH_LONG).show()
                    } else {
                        val added = if (result.added.isEmpty()) "" else "Added ${result.added.joinToString(", ")}.\n\n"
                        AlertDialog.Builder(this)
                            .setTitle(if (result.added.isEmpty()) "Not added" else "Some files were not added")
                            .setMessage(added + result.problems.joinToString("\n\n"))
                            .setPositiveButton("OK", null)
                            .show()
                    }
                }
            }
        }.start()
    }

    private fun showMenu(game: Game, anchor: View) {
        val menu = PopupMenu(this, anchor, Gravity.END)
        menu.menu.add(0, MENU_PLAY, 0, "Play")
        menu.menu.add(0, MENU_OPTIONS, 1, "Options…")
        menu.menu.add(0, MENU_SHORTCUT, 2, "Add to home screen")
        menu.menu.add(0, MENU_SHARE, 3, "Share…")
        menu.menu.add(0, MENU_RENAME, 4, "Rename…")
        menu.menu.add(0, MENU_RESET, 5, "Delete save data…").isEnabled = library.hasSaveData(game)
        menu.menu.add(0, MENU_REMOVE, 6, "Remove…")
        menu.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                MENU_PLAY -> play(game)
                MENU_OPTIONS -> showOptions(game)
                MENU_SHORTCUT -> addShortcut(game)
                MENU_SHARE -> share(game)
                MENU_RENAME -> showRename(game)
                MENU_RESET -> confirmReset(game)
                MENU_REMOVE -> confirmRemove(game)
            }
            true
        }
        menu.show()
    }

    private fun share(game: Game) {
        val uri = DocumentsContract.buildDocumentUri(
            "$packageName.provider", "${DocumentsProvider.ROOT_ID}/touchHLE_apps/${game.file.name}"
        )
        val send = Intent(Intent.ACTION_SEND)
            .setType("application/octet-stream")
            .putExtra(Intent.EXTRA_STREAM, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        send.clipData = ClipData.newRawUri(game.file.name, uri)
        startActivity(
            Intent.createChooser(send, "Share ${label(game)}").putExtra(
                Intent.EXTRA_EXCLUDE_COMPONENTS,
                arrayOf(ComponentName(this, LibraryActivity::class.java))
            )
        )
    }

    private fun addShortcut(game: Game) {
        if (!Shortcuts.supported(this) || !Shortcuts.pin(this, game)) {
            Toast.makeText(this, "This home screen does not accept shortcuts from apps", Toast.LENGTH_LONG).show()
        }
    }

    private fun dialogContent(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(24), dp(12), dp(24), 0)
    }

    private fun caption(text: String): TextView = TextView(this).apply {
        this.text = text
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
        setTextColor(themeColor(android.R.attr.textColorSecondary))
        setPadding(0, dp(12), 0, dp(2))
    }

    private fun spinner(labels: List<String>, selected: Int): Spinner = Spinner(this).apply {
        adapter = ArrayAdapter(
            this@LibraryActivity, android.R.layout.simple_spinner_item, labels
        ).apply { setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item) }
        setSelection(selected.coerceAtLeast(0))
    }

    private fun showOptions(game: Game) {
        val options = GameOptions.parse(library.options(game.key))
        val content = dialogContent()

        content.addView(caption("Device"))
        val device = spinner(
            GameOptions.DEVICES.map { it.second },
            GameOptions.DEVICES.indexOfFirst { it.first == options.device }
        )
        content.addView(device)

        content.addView(caption("Orientation at start"))
        val orientation = spinner(
            GameOptions.ORIENTATIONS.map { it.second },
            GameOptions.ORIENTATIONS.indexOfFirst { it.first == options.orientation }
        )
        content.addView(orientation)

        content.addView(caption("Rendering scale"))
        val scale = spinner(
            GameOptions.SCALES.map { it.second },
            GameOptions.SCALES.indexOfFirst { it.first == options.scale }
        )
        content.addView(scale)

        val network = CheckBox(this).apply {
            text = "Allow network access"
            isChecked = options.networkAccess
        }
        content.addView(network, LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = dp(12) })

        val unlocks = CheckBox(this).apply {
            text = "Sell locked characters and worlds for points"
            isChecked = !options.originalStore
        }
        content.addView(unlocks)
        content.addView(caption("Mega Jump: the ones once sold for real money, or hidden by the store."))

        val borrowArt = CheckBox(this).apply {
            text = "Use another build's pictures for downloadable items"
            isChecked = options.borrowStoreArt
        }
        content.addView(borrowArt)
        content.addView(caption("Mega Jump 16 to 20: copies the pictures of characters and worlds the game used to download from another build in the library, such as 21.0.4."))

        content.addView(caption("Score server for this build"))
        val scoreServer = EditText(this).apply {
            setText(options.scoreServer)
            hint = "The one in Online"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSingleLine(true)
        }
        content.addView(scoreServer)

        content.addView(caption("Player name for this build"))
        val playerName = EditText(this).apply {
            setText(options.playerName)
            hint = "The one in Online"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            setSingleLine(true)
        }
        content.addView(playerName)

        content.addView(caption("Other touchHLE options"))
        val other = EditText(this).apply {
            setText(options.other)
            hint = "For example --fps-limit=30"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            setSingleLine(false)
        }
        content.addView(other)
        content.addView(
            caption("These apply to this build only. Every option is described in OPTIONS_HELP.txt in touchHLE's folder.")
        )

        val dialog = AlertDialog.Builder(this)
            .setTitle("Options for ${label(game)}")
            .setView(ScrollView(this).apply { addView(content) })
            .setPositiveButton("Save", null)
            .setNegativeButton("Cancel", null)
            .show()
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val problem = GameOptions.problem(other.text.toString())
            if (problem != null) {
                other.error = problem
            } else {
                library.setOptions(
                    game.key,
                    GameOptions(
                        GameOptions.DEVICES[device.selectedItemPosition].first,
                        GameOptions.ORIENTATIONS[orientation.selectedItemPosition].first,
                        GameOptions.SCALES[scale.selectedItemPosition].first,
                        network.isChecked,
                        other.text.toString(),
                        scoreServer.text.toString(),
                        playerName.text.toString(),
                        !unlocks.isChecked,
                        borrowArt.isChecked,
                    ).text()
                )
                ScoresWidget.refreshAll(this)
                dialog.dismiss()
            }
        }
    }

    private fun showOnline() {
        val content = dialogContent()
        content.addView(caption("Score server address"))
        val server = EditText(this).apply {
            setText(library.scoreServer)
            hint = "https://scores.example.workers.dev"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSingleLine(true)
        }
        content.addView(server)
        content.addView(caption("Your name on the leaderboards"))
        val name = EditText(this).apply {
            setText(library.playerName)
            hint = "Player"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS
            setSingleLine(true)
        }
        content.addView(name)
        content.addView(
            caption(
                "With a score server set, games post their scores to it and show its " +
                    "leaderboards. Leave the address empty to play offline. The server is " +
                    "one you or someone you know runs; see dev-docs/online.md."
            )
        )

        val dialog = AlertDialog.Builder(this)
            .setTitle("Online scores")
            .setView(ScrollView(this).apply { addView(content) })
            .setPositiveButton("Save", null)
            .setNegativeButton("Cancel", null)
            .setNeutralButton("Forget me…", null)
            .show()
        dialog.getButton(AlertDialog.BUTTON_NEUTRAL).apply {
            isEnabled = library.scoreServer.isNotEmpty()
            setOnClickListener {
                dialog.dismiss()
                confirmForget()
            }
        }
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val address = server.text.toString().trim().trimEnd('/')
            val hasScheme = address.startsWith("http://") || address.startsWith("https://")
            if (address.isNotEmpty() && (!hasScheme || address.contains(' '))) {
                server.error = "The address must start with http:// or https:// and have no spaces"
            } else {
                library.scoreServer = address
                library.playerName = name.text.toString()
                ScoresWidget.refreshAll(this)
                dialog.dismiss()
            }
        }
    }

    private fun confirmForget() {
        val server = library.scoreServer
        AlertDialog.Builder(this)
            .setTitle("Forget me on this server?")
            .setMessage(
                "touchHLE will ask $server to delete your player and every score this copy of " +
                    "touchHLE has posted there. This cannot be undone.\n\nThe next game you start " +
                    "while this address is set makes you a new player on the server. Clear the " +
                    "address in “Online” to stop that."
            )
            .setPositiveButton("Forget me") { _, _ -> forget() }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun forget() {
        val progress = AlertDialog.Builder(this)
            .setMessage("Asking the score server…")
            .setCancelable(false)
            .show()
        Thread {
            val (title, message) = try {
                when (library.forgetScoreServer()) {
                    Forgotten.DELETED -> "Forgotten" to "The server has deleted your player and scores."
                    Forgotten.UNKNOWN -> "Forgotten" to
                        "The server no longer knew this copy of touchHLE, so it had nothing left to delete."
                    Forgotten.NOT_REGISTERED -> "Nothing to forget" to
                        "This copy of touchHLE has no player on that server, so there was nothing to delete."
                }
            } catch (e: ScoreServerException) {
                "Not forgotten" to "${e.message?.replaceFirstChar { it.uppercase() }}.\n\nNothing was deleted. Try again later."
            }
            runOnUiThread {
                if (!isFinishing && !isDestroyed) {
                    progress.dismiss()
                    AlertDialog.Builder(this)
                        .setTitle(title)
                        .setMessage(message)
                        .setPositiveButton("OK", null)
                        .show()
                }
            }
        }.start()
    }

    private fun showAbout() {
        AlertDialog.Builder(this)
            .setTitle("touchHLE_MJ")
            .setMessage(
                "Version ${AppVersion.name} (${AppVersion.code}), based on touchHLE " +
                    "${AppVersion.base}.\n\n" +
                    "touchHLE_MJ is a fork of touchHLE for running Mega Jump. It is not made or " +
                    "supported by the touchHLE project.\n\n" +
                    "Source code: ${AppVersion.SOURCE_URL}, under the Mozilla Public License " +
                    "2.0. This app is licensed under the GNU General Public License, version 3 " +
                    "or later.\n\n" +
                    "Only use it with games you have obtained legally."
            )
            .setPositiveButton("OK", null)
            .setNeutralButton("Licences") { _, _ ->
                startActivity(Intent(this, LicencesActivity::class.java))
            }
            .show()
    }

    private fun showRename(game: Game) {
        val name = EditText(this).apply {
            setText(library.name(game))
            hint = game.summary.displayName
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS
            setSingleLine(true)
            selectAll()
        }
        val content = dialogContent()
        content.addView(name)
        content.addView(caption("Leave empty to use the game's own name. Home screen shortcuts always use the game's own name."))
        val dialog = AlertDialog.Builder(this)
            .setTitle("Rename")
            .setView(content)
            .setPositiveButton("Save") { _, _ ->
                library.rename(game, name.text.toString())
                reload()
            }
            .setNegativeButton("Cancel", null)
            .create()
        dialog.window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE)
        dialog.show()
        name.requestFocus()
    }

    private fun confirmReset(game: Game) {
        AlertDialog.Builder(this)
            .setTitle("Delete save data?")
            .setMessage("Scores, progress and settings of ${label(game)} will be deleted. Other builds keep theirs. This cannot be undone.")
            .setPositiveButton("Delete") { _, _ ->
                library.resetSaveData(game)
                Toast.makeText(this, "Save data deleted", Toast.LENGTH_SHORT).show()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun confirmRemove(game: Game) {
        val withSaveData = CheckBox(this).apply {
            text = "Also delete its save data"
            isEnabled = library.hasSaveData(game)
        }
        val content = dialogContent()
        content.addView(withSaveData)
        AlertDialog.Builder(this)
            .setTitle("Remove ${label(game)}?")
            .setMessage("Its file will be deleted from touchHLE's folder. This cannot be undone.")
            .setView(content)
            .setPositiveButton("Remove") { _, _ ->
                library.remove(game, withSaveData.isChecked)
                reload()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun subtitle(game: Game): String {
        val played = library.lastPlayedMillis(game)
        val now = System.currentTimeMillis()
        val when_ = when {
            played == 0L -> "not played yet"
            now - played < DateUtils.MINUTE_IN_MILLIS -> "played just now"
            else -> "played " + DateUtils.getRelativeTimeSpanString(played, now, DateUtils.MINUTE_IN_MILLIS)
        }
        val version = game.summary.version
        return if (version.isEmpty()) when_ else "Version $version · $when_"
    }

    private class Row(val icon: ImageView, val name: TextView, val subtitle: TextView, val more: TextView)

    private inner class GameAdapter : BaseAdapter() {
        override fun getCount(): Int = games.size
        override fun getItem(position: Int): Any = games[position]
        override fun getItemId(position: Int): Long = position.toLong()

        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            val view = convertView ?: newRow()
            val row = view.tag as Row
            val game = games[position]
            if (game.icon != null) {
                row.icon.setImageBitmap(game.icon)
            } else {
                row.icon.setImageResource(BuildConfig.APP_ICON)
            }
            row.name.text = library.name(game)
            row.subtitle.text = subtitle(game)
            row.more.setOnClickListener { showMenu(game, row.more) }
            return view
        }

        private fun newRow(): View {
            val context = this@LibraryActivity
            val icon = ImageView(context).apply {
                scaleType = ImageView.ScaleType.FIT_XY
                outlineProvider = object : ViewOutlineProvider() {
                    override fun getOutline(view: View, outline: Outline) {
                        outline.setRoundRect(0, 0, view.width, view.height, view.width * 10f / 57f)
                    }
                }
                clipToOutline = true
            }
            val name = TextView(context).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 17f)
                setTextColor(themeColor(android.R.attr.textColorPrimary))
                setSingleLine(true)
                ellipsize = TextUtils.TruncateAt.END
            }
            val subtitle = TextView(context).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                setTextColor(themeColor(android.R.attr.textColorSecondary))
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
            }
            val more = TextView(context).apply {
                text = "⋮"
                contentDescription = "More actions"
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 22f)
                setTextColor(themeColor(android.R.attr.textColorSecondary))
            }
            val texts = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), 0, dp(8), 0)
                addView(name)
                addView(subtitle)
            }
            return LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(20), dp(10), dp(4), dp(10))
                descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
                addView(icon, LinearLayout.LayoutParams(dp(57), dp(57)))
                addView(texts, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(more, LinearLayout.LayoutParams(dp(48), dp(48)))
                tag = Row(icon, name, subtitle, more)
            }
        }
    }

    companion object {
        const val ACTION_OPTIONS = "org.touchhle.android.action.OPTIONS"
        private const val REQUEST_ADD = 1
        private const val MENU_PLAY = 1
        private const val MENU_OPTIONS = 2
        private const val MENU_SHORTCUT = 3
        private const val MENU_RENAME = 4
        private const val MENU_RESET = 5
        private const val MENU_REMOVE = 6
        private const val MENU_SHARE = 7
    }
}
