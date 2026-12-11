/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
package org.touchhle.android

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Shader
import android.graphics.drawable.Drawable
import kotlin.random.Random

/**
 * The background of the high scores: a dusk sky with stars and a podium
 * along the bottom. It is drawn, so the app carries no game's art.
 */
class ScoresBackground : Drawable() {
    private val sky = Paint()
    private val star = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x66FFFFFF }
    private val podium = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stars: List<Triple<Float, Float, Float>> = Random(7).let { random ->
        List(60) { Triple(random.nextFloat(), random.nextFloat() * 0.7f, 1f + random.nextFloat() * 2f) }
    }

    override fun draw(canvas: Canvas) {
        val width = bounds.width().toFloat()
        val height = bounds.height().toFloat()
        sky.shader = LinearGradient(
            0f, 0f, 0f, height,
            intArrayOf(0xFF141A3A.toInt(), 0xFF3B2D6B.toInt(), 0xFF8A4F7D.toInt()),
            floatArrayOf(0f, 0.6f, 1f),
            Shader.TileMode.CLAMP,
        )
        canvas.drawRect(0f, 0f, width, height, sky)
        for ((x, y, radius) in stars) {
            canvas.drawCircle(x * width, y * height, radius * width / 400f, star)
        }
        val step = width / 3f
        val bottom = height
        for ((index, rise) in listOf(0.10f, 0.16f, 0.07f).withIndex()) {
            podium.color = intArrayOf(0x33C0C0FF, 0x44FFE08A, 0x33E0A070)[index]
            canvas.drawRect(index * step, bottom - rise * height, (index + 1) * step, bottom, podium)
        }
    }

    override fun setAlpha(alpha: Int) {}

    override fun setColorFilter(colorFilter: ColorFilter?) {}

    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.OPAQUE
}
