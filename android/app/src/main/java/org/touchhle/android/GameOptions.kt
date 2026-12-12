/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

class GameOptions(
    var device: String = "",
    var orientation: String = "",
    var scale: Int = 1,
    var networkAccess: Boolean = false,
    var other: String = "",
    var scoreServer: String = "",
    var playerName: String = "",
    var originalStore: Boolean = false,
    var borrowStoreArt: Boolean = false,
) {
    fun text(): String {
        val options = ArrayList<String>()
        if (device.isNotEmpty()) {
            options.add(device)
        }
        if (orientation.isNotEmpty()) {
            options.add(orientation)
        }
        if (scale > 1) {
            options.add("--scale-hack=$scale")
        }
        if (networkAccess) {
            options.add(NETWORK_ACCESS)
        }
        if (originalStore) {
            options.add(ORIGINAL_STORE)
        }
        if (borrowStoreArt) {
            options.add(BORROW_STORE_ART)
        }
        if (scoreServer.isNotBlank()) {
            options.add(SCORE_SERVER + scoreServer.trim())
        }
        if (playerName.isNotBlank()) {
            options.add(PLAYER_NAME + encodeName(playerName.trim()))
        }
        options.addAll(other.trim().split(Regex("\\s+")).filter { it.isNotEmpty() })
        return options.joinToString(" ")
    }

    companion object {
        const val NETWORK_ACCESS = "--allow-network-access"
        const val ORIGINAL_STORE = "--original-store"
        const val BORROW_STORE_ART = "--borrow-store-art"
        const val SCORE_SERVER = "--score-server="
        const val PLAYER_NAME = "--player-name="

        /** Player names may contain spaces, so they are percent-encoded. */
        fun encodeName(name: String): String =
            java.net.URLEncoder.encode(name, "UTF-8").replace("+", "%20")
        val DEVICES = listOf(
            "" to "Chosen for the game",
            "--device=iPhone" to "iPhone",
            "--device=iPhone4" to "iPhone 4 (Retina)",
            "--device=iPhone5" to "iPhone 5 (Retina, taller)",
            "--device=iPad" to "iPad (universal apps)",
        )
        val ORIENTATIONS = listOf(
            "" to "Chosen by the game",
            "--landscape-left" to "Landscape, turned left",
            "--landscape-right" to "Landscape, turned right",
            "--upside-down" to "Upside down",
        )
        val SCALES = listOf(
            1 to "1× (original)",
            2 to "2×",
            3 to "3×",
            4 to "4×",
        )

        fun parse(text: String): GameOptions {
            val options = GameOptions()
            val other = ArrayList<String>()
            for (option in text.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }) {
                val scale = option.removePrefix("--scale-hack=").toIntOrNull()
                when {
                    DEVICES.any { it.first == option && option.isNotEmpty() } -> options.device = option
                    ORIENTATIONS.any { it.first == option } -> options.orientation = option
                    option.startsWith("--scale-hack=") && SCALES.any { it.first == scale } ->
                        options.scale = scale!!
                    option == NETWORK_ACCESS -> options.networkAccess = true
                    option == ORIGINAL_STORE -> options.originalStore = true
                    option == BORROW_STORE_ART -> options.borrowStoreArt = true
                    option.startsWith(SCORE_SERVER) -> options.scoreServer = option.removePrefix(SCORE_SERVER)
                    option.startsWith(PLAYER_NAME) ->
                        options.playerName = java.net.URLDecoder.decode(option.removePrefix(PLAYER_NAME), "UTF-8")
                    else -> other.add(option)
                }
            }
            options.other = other.joinToString(" ")
            return options
        }

        fun problem(other: String): String? {
            val bad = other.trim().split(Regex("\\s+")).firstOrNull { it.isNotEmpty() && !it.startsWith("--") }
            return bad?.let { "“$it” is not an option: options start with --" }
        }
    }
}
