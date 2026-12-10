/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import java.io.File

class AppSummary(
    val displayName: String,
    val version: String,
    val identifier: String,
    val sandboxName: String,
    val iconPng: ByteArray,
)

class AppBundleException(message: String) : Exception(message)

object AppBundle {
    init {
        for (library in arrayOf("c++_shared", "SDL2", "touchHLE")) {
            System.loadLibrary(library)
        }
    }

    @JvmStatic
    private external fun nativeSummary(path: ByteArray): ByteArray

    fun read(file: File): AppSummary = parse(nativeSummary(file.path.toByteArray()))

    fun parse(reply: ByteArray): AppSummary {
        val lines = ArrayList<String>()
        var start = 0
        while (lines.size < 5) {
            var end = start
            while (end < reply.size && reply[end] != '\n'.code.toByte()) {
                end++
            }
            lines.add(String(reply, start, end - start))
            start = minOf(end + 1, reply.size)
            if (lines[0] != "OK" && lines.size == 2) {
                throw AppBundleException(lines[1])
            }
            if (end >= reply.size && lines.size < 5) {
                throw AppBundleException("touchHLE could not read this app")
            }
        }
        return AppSummary(lines[1], lines[2], lines[3], lines[4], reply.copyOfRange(start, reply.size))
    }
}
