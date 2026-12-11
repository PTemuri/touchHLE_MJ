/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import java.io.File

enum class Forgotten { DELETED, UNKNOWN, NOT_REGISTERED }

class ScoreServerException(message: String) : Exception(message)

object ScoreServer {
    init {
        AppBundle
    }

    @JvmStatic
    private external fun nativeForget(server: ByteArray, directory: ByteArray): ByteArray

    /** Blocks until the server has replied. */
    fun forget(server: String, directory: File): Forgotten {
        val lines = String(nativeForget(server.toByteArray(), directory.path.toByteArray())).split('\n')
        if (lines[0] != "OK") {
            throw ScoreServerException(lines.getOrElse(1) { "the request failed" })
        }
        return when (lines.getOrNull(1)) {
            "FORGOTTEN" -> Forgotten.DELETED
            "UNKNOWN" -> Forgotten.UNKNOWN
            else -> Forgotten.NOT_REGISTERED
        }
    }
}
