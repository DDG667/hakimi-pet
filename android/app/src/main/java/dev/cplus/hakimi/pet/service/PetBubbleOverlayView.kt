package dev.cplus.hakimi.pet.service

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Build
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.view.View
import kotlin.math.ceil

@SuppressLint("ViewConstructor")
class PetBubbleOverlayView(context: Context) : View(context) {

    private val dp = resources.displayMetrics.density
    private val padH = 13.5f * dp
    private val padV = 9.5f * dp
    private val tailH = 7.5f * dp
    private val tailHalfW = 6.5f * dp
    private val cornerRadius = 18f * dp
    private val strokePad = 2f * dp

    private val bubbleFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(240, 26, 29, 44)
        style = Paint.Style.FILL
    }
    private val bubbleStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(178, 122, 162, 247)
        style = Paint.Style.STROKE
        strokeWidth = 1.3f * dp
    }
    private val bubbleTailPath = Path()

    // NOTE: TextPaint defines its own `density = 1.0f` field; use `dp` to avoid shadowing.
    private val textPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        this.density = dp
        color = Color.rgb(230, 236, 255) // #e6ecff
        textSize = 13.2f * dp
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }

    private var cachedText: String = ""
    private var cachedMaxWidthPx: Int = 0
    private var cachedLayout: StaticLayout? = null
    private var bubbleStyle: String = "normal"
    private var bubbleAlpha: Float = 0f
    private var tailCenterX: Float = 0f
    private var tailOnTop: Boolean = false
    private var bodyWidthPx: Float = 0f
    private var bodyHeightPx: Float = 0f
    private var bubbleWinW: Int = 0
    private var bubbleWinH: Int = 0

    private fun ensureLayout(text: String, maxWidthPx: Int): StaticLayout {
        val existing = cachedLayout
        if (existing != null && cachedText == text && cachedMaxWidthPx == maxWidthPx) {
            return existing
        }
        val maxTextW = minOf(
            (236f * dp).toInt(),
            (maxWidthPx - padH * 2 - strokePad * 2).toInt(),
        ).coerceAtLeast(80)
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, textPaint, maxTextW)
            .setAlignment(Layout.Alignment.ALIGN_CENTER)
            .setIncludePad(false)
            .setLineSpacing(2.5f * dp, 1.12f)
            .setMaxLines(4)
            .setEllipsize(TextUtils.TruncateAt.END)
            .build()
        val textW = (0 until layout.lineCount).maxOfOrNull { layout.getLineWidth(it) } ?: 0f
        val maxBodyW = (maxWidthPx - strokePad * 2).coerceAtLeast(64f * dp)
        val bw = (textW + padH * 2).coerceIn(64f * dp, maxBodyW)
        val bh = layout.height + padV * 2
        cachedText = text
        cachedMaxWidthPx = maxWidthPx
        cachedLayout = layout
        bodyWidthPx = bw
        bodyHeightPx = bh
        bubbleWinW = ceil((bw + strokePad * 2).toDouble()).toInt().coerceAtLeast(1)
        bubbleWinH = ceil((bh + tailH + strokePad * 2).toDouble()).toInt().coerceAtLeast(1)
        return layout
    }

    fun measureBubble(text: String, maxWidthPx: Int): Pair<Int, Int> {
        ensureLayout(text, maxWidthPx)
        return bubbleWinW to bubbleWinH
    }

    fun updateBubble(
        text: String?,
        style: String,
        alpha: Float,
        tailCenterX: Float,
        tailOnTop: Boolean,
        maxWidthPx: Int,
    ) {
        if (text.isNullOrBlank() || alpha <= 0.02f) {
            bubbleAlpha = 0f
            cachedText = ""
            cachedLayout = null
            invalidate()
            return
        }
        val prevW = bubbleWinW
        val prevH = bubbleWinH
        ensureLayout(text, maxWidthPx)
        bubbleStyle = style
        bubbleAlpha = alpha.coerceIn(0f, 1f)
        this.tailCenterX = tailCenterX
        this.tailOnTop = tailOnTop
        if (measuredWidth != bubbleWinW || measuredHeight != bubbleWinH || prevW != bubbleWinW || prevH != bubbleWinH) {
            requestLayout()
        }
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(bubbleWinW.coerceAtLeast(1), bubbleWinH.coerceAtLeast(1))
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val layout = cachedLayout ?: return
        val fade = bubbleAlpha.coerceIn(0f, 1f)
        if (fade <= 0.02f) return

        val isDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        val (fillColor, fillBaseA, strokeColor, strokeBaseA, fgColor) = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (isDark) {
                val bg = context.getColor(android.R.color.system_neutral1_900)
                val fg = context.getColor(android.R.color.system_neutral1_50)
                when (bubbleStyle) {
                    "angry" -> arrayOf(Color.rgb(68, 28, 38), 244, Color.rgb(255, 138, 158), 224, fg)
                    "roast" -> arrayOf(bg, 240, context.getColor(android.R.color.system_accent3_200), 210, fg)
                    else -> arrayOf(bg, 240, context.getColor(android.R.color.system_accent1_200), 190, fg)
                }
            } else {
                val bg = context.getColor(android.R.color.system_neutral1_50)
                val fg = context.getColor(android.R.color.system_neutral1_900)
                when (bubbleStyle) {
                    "angry" -> arrayOf(Color.rgb(255, 232, 236), 246, Color.rgb(186, 26, 26), 205, fg)
                    "roast" -> arrayOf(bg, 244, context.getColor(android.R.color.system_accent3_600), 200, fg)
                    else -> arrayOf(bg, 244, context.getColor(android.R.color.system_accent1_600), 180, fg)
                }
            }
        } else if (isDark) {
            val fg = Color.rgb(230, 236, 255)
            when (bubbleStyle) {
                "angry" -> arrayOf(Color.rgb(44, 24, 38), 244, Color.rgb(247, 118, 142), 224, fg)
                "roast" -> arrayOf(Color.rgb(34, 26, 48), 242, Color.rgb(187, 154, 247), 200, fg)
                else -> arrayOf(Color.rgb(26, 29, 44), 240, Color.rgb(122, 162, 247), 178, fg)
            }
        } else {
            val fg = Color.rgb(25, 27, 36)
            when (bubbleStyle) {
                "angry" -> arrayOf(Color.rgb(255, 232, 236), 246, Color.rgb(186, 26, 26), 205, fg)
                "roast" -> arrayOf(Color.rgb(244, 240, 255), 244, Color.rgb(111, 78, 179), 200, fg)
                else -> arrayOf(Color.rgb(248, 249, 255), 244, Color.rgb(59, 102, 196), 180, fg)
            }
        }
        bubbleFillPaint.color = fillColor
        bubbleFillPaint.alpha = (fillBaseA * fade).toInt().coerceIn(0, 255)
        bubbleStrokePaint.color = strokeColor
        bubbleStrokePaint.alpha = (strokeBaseA * fade).toInt().coerceIn(0, 255)
        textPaint.color = fgColor
        textPaint.alpha = (255 * fade).toInt().coerceIn(0, 255)

        val bodyTop = if (tailOnTop) strokePad + tailH else strokePad
        val rect = RectF(strokePad, bodyTop, strokePad + bodyWidthPx, bodyTop + bodyHeightPx)

        canvas.drawRoundRect(rect, cornerRadius, cornerRadius, bubbleFillPaint)
        canvas.drawRoundRect(rect, cornerRadius, cornerRadius, bubbleStrokePaint)

        val minTailX = rect.left + cornerRadius * 0.7f + tailHalfW
        val maxTailX = (rect.right - cornerRadius * 0.7f - tailHalfW).coerceAtLeast(minTailX)
        val cxTail = tailCenterX.coerceIn(minTailX, maxTailX)

        if (tailOnTop) {
            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.top + 1.2f * dp)
            bubbleTailPath.lineTo(cxTail, rect.top - tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.top + 1.2f * dp)
            bubbleTailPath.close()
            canvas.drawPath(bubbleTailPath, bubbleFillPaint)

            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.top + 0.3f * dp)
            bubbleTailPath.lineTo(cxTail, rect.top - tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.top + 0.3f * dp)
            canvas.drawPath(bubbleTailPath, bubbleStrokePaint)
        } else {
            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.bottom - 1.2f * dp)
            bubbleTailPath.lineTo(cxTail, rect.bottom + tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.bottom - 1.2f * dp)
            bubbleTailPath.close()
            canvas.drawPath(bubbleTailPath, bubbleFillPaint)

            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.bottom - 0.3f * dp)
            bubbleTailPath.lineTo(cxTail, rect.bottom + tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.bottom - 0.3f * dp)
            canvas.drawPath(bubbleTailPath, bubbleStrokePaint)
        }

        canvas.save()
        canvas.translate(rect.left + (rect.width() - layout.width) / 2f, rect.top + padV)
        layout.draw(canvas)
        canvas.restore()
    }
}
