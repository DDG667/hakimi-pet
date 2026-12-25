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

    private var dp = 1f
    private var padH = 0f
    private var padV = 0f
    private var tailH = 0f
    private var tailHalfW = 0f
    private var cornerRadius = 0f
    private var strokePad = 0f

    private val bubbleFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(240, 26, 29, 44)
        style = Paint.Style.FILL
    }
    private val bubbleStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(178, 122, 162, 247)
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
    }
    private val bodyRect = RectF()
    private val bubblePath = Path()
    private val tailPath = Path()

    // NOTE: TextPaint defines its own `density = 1.0f` field; use `dp` to avoid shadowing.
    private val textPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(230, 236, 255) // #e6ecff
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }

    private var cachedText: String = ""
    private var cachedMaxWidthPx: Int = 0
    private var cachedDensity: Float = 0f
    private var cachedFontScale: Float = 0f
    private var cachedLayout: StaticLayout? = null
    private var bubbleStyle: String = "normal"
    private var bubbleAlpha: Float = 0f
    private var tailCenterX: Float = 0f
    private var tailOnTop: Boolean = false
    private var bodyWidthPx: Float = 0f
    private var bodyHeightPx: Float = 0f
    private var bubbleWinW: Int = 0
    private var bubbleWinH: Int = 0

    private var cachedPathW: Float = -1f
    private var cachedPathH: Float = -1f
    private var cachedPathTailX: Float = Float.NaN
    private var cachedPathTailOnTop: Boolean = false
    private var cachedPathDp: Float = -1f

    private var cachedColorValid: Boolean = false
    private var cachedIsDark: Boolean = false
    private var cachedColorStyle: String = ""
    private var cachedFillColor: Int = 0
    private var cachedFillBaseA: Int = 240
    private var cachedStrokeColor: Int = 0
    private var cachedStrokeBaseA: Int = 180
    private var cachedFgColor: Int = 0

    init {
        refreshMetrics(resources.displayMetrics.density, resources.configuration.fontScale)
    }

    private fun refreshMetrics(density: Float, fontScale: Float) {
        val safeDensity = density.coerceAtLeast(0.5f)
        val safeFontScale = fontScale.coerceAtLeast(0.5f)
        dp = safeDensity
        padH = 13.5f * dp
        padV = 9.5f * dp
        tailH = 7.5f * dp
        tailHalfW = 6.5f * dp
        cornerRadius = 18f * dp
        strokePad = 2f * dp
        bubbleStrokePaint.strokeWidth = 1.3f * dp
        textPaint.density = dp
        textPaint.textSize = 13.2f * dp * safeFontScale
    }

    private fun ensureLayout(text: String, maxWidthPx: Int): StaticLayout {
        val currentDensity = resources.displayMetrics.density
        val currentFontScale = resources.configuration.fontScale
        val existing = cachedLayout
        if (existing != null &&
            cachedText == text &&
            cachedMaxWidthPx == maxWidthPx &&
            cachedDensity == currentDensity &&
            cachedFontScale == currentFontScale
        ) {
            return existing
        }
        if (cachedDensity != currentDensity || cachedFontScale != currentFontScale) {
            refreshMetrics(currentDensity, currentFontScale)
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
        cachedDensity = currentDensity
        cachedFontScale = currentFontScale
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
        val existing = cachedLayout ?: return
        val fade = bubbleAlpha.coerceIn(0f, 1f)
        if (fade <= 0.02f) return
        val layout = if (cachedDensity != resources.displayMetrics.density ||
            cachedFontScale != resources.configuration.fontScale
        ) {
            ensureLayout(cachedText, cachedMaxWidthPx)
        } else {
            existing
        }

        val isDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        if (!cachedColorValid || cachedIsDark != isDark || cachedColorStyle != bubbleStyle) {
            cachedColorValid = true
            cachedIsDark = isDark
            cachedColorStyle = bubbleStyle
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                if (isDark) {
                    val bg = context.getColor(android.R.color.system_neutral1_900)
                    cachedFgColor = context.getColor(android.R.color.system_neutral1_50)
                    when (bubbleStyle) {
                        "angry" -> {
                            cachedFillColor = Color.rgb(68, 28, 38)
                            cachedFillBaseA = 244
                            cachedStrokeColor = Color.rgb(255, 138, 158)
                            cachedStrokeBaseA = 224
                        }
                        "roast" -> {
                            cachedFillColor = bg
                            cachedFillBaseA = 240
                            cachedStrokeColor = context.getColor(android.R.color.system_accent3_200)
                            cachedStrokeBaseA = 210
                        }
                        else -> {
                            cachedFillColor = bg
                            cachedFillBaseA = 240
                            cachedStrokeColor = context.getColor(android.R.color.system_accent1_200)
                            cachedStrokeBaseA = 190
                        }
                    }
                } else {
                    val bg = context.getColor(android.R.color.system_neutral1_50)
                    cachedFgColor = context.getColor(android.R.color.system_neutral1_900)
                    when (bubbleStyle) {
                        "angry" -> {
                            cachedFillColor = Color.rgb(255, 232, 236)
                            cachedFillBaseA = 246
                            cachedStrokeColor = Color.rgb(186, 26, 26)
                            cachedStrokeBaseA = 205
                        }
                        "roast" -> {
                            cachedFillColor = bg
                            cachedFillBaseA = 244
                            cachedStrokeColor = context.getColor(android.R.color.system_accent3_600)
                            cachedStrokeBaseA = 200
                        }
                        else -> {
                            cachedFillColor = bg
                            cachedFillBaseA = 244
                            cachedStrokeColor = context.getColor(android.R.color.system_accent1_600)
                            cachedStrokeBaseA = 180
                        }
                    }
                }
            } else if (isDark) {
                cachedFgColor = Color.rgb(230, 236, 255)
                when (bubbleStyle) {
                    "angry" -> {
                        cachedFillColor = Color.rgb(44, 24, 38)
                        cachedFillBaseA = 244
                        cachedStrokeColor = Color.rgb(247, 118, 142)
                        cachedStrokeBaseA = 224
                    }
                    "roast" -> {
                        cachedFillColor = Color.rgb(34, 26, 48)
                        cachedFillBaseA = 242
                        cachedStrokeColor = Color.rgb(187, 154, 247)
                        cachedStrokeBaseA = 200
                    }
                    else -> {
                        cachedFillColor = Color.rgb(26, 29, 44)
                        cachedFillBaseA = 240
                        cachedStrokeColor = Color.rgb(122, 162, 247)
                        cachedStrokeBaseA = 178
                    }
                }
            } else {
                cachedFgColor = Color.rgb(25, 27, 36)
                when (bubbleStyle) {
                    "angry" -> {
                        cachedFillColor = Color.rgb(255, 232, 236)
                        cachedFillBaseA = 246
                        cachedStrokeColor = Color.rgb(186, 26, 26)
                        cachedStrokeBaseA = 205
                    }
                    "roast" -> {
                        cachedFillColor = Color.rgb(244, 240, 255)
                        cachedFillBaseA = 244
                        cachedStrokeColor = Color.rgb(111, 78, 179)
                        cachedStrokeBaseA = 200
                    }
                    else -> {
                        cachedFillColor = Color.rgb(248, 249, 255)
                        cachedFillBaseA = 244
                        cachedStrokeColor = Color.rgb(59, 102, 196)
                        cachedStrokeBaseA = 180
                    }
                }
            }
        }
        bubbleFillPaint.color = cachedFillColor
        bubbleFillPaint.alpha = (cachedFillBaseA * fade).toInt().coerceIn(0, 255)
        bubbleStrokePaint.color = cachedStrokeColor
        bubbleStrokePaint.alpha = (cachedStrokeBaseA * fade).toInt().coerceIn(0, 255)
        textPaint.color = cachedFgColor
        textPaint.alpha = (255 * fade).toInt().coerceIn(0, 255)

        val bodyTop = if (tailOnTop) strokePad + tailH else strokePad
        bodyRect.set(strokePad, bodyTop, strokePad + bodyWidthPx, bodyTop + bodyHeightPx)

        val minTailX = bodyRect.left + cornerRadius * 0.7f + tailHalfW
        val maxTailX = (bodyRect.right - cornerRadius * 0.7f - tailHalfW).coerceAtLeast(minTailX)
        val cxTail = tailCenterX.coerceIn(minTailX, maxTailX)

        if (cachedPathW != bodyWidthPx ||
            cachedPathH != bodyHeightPx ||
            cachedPathTailX != cxTail ||
            cachedPathTailOnTop != tailOnTop ||
            cachedPathDp != dp
        ) {
            bubblePath.reset()
            bubblePath.addRoundRect(bodyRect, cornerRadius, cornerRadius, Path.Direction.CW)
            tailPath.reset()
            if (tailOnTop) {
                tailPath.moveTo(cxTail - tailHalfW, bodyRect.top + 1.5f * dp)
                tailPath.lineTo(cxTail, bodyRect.top - tailH)
                tailPath.lineTo(cxTail + tailHalfW, bodyRect.top + 1.5f * dp)
            } else {
                tailPath.moveTo(cxTail - tailHalfW, bodyRect.bottom - 1.5f * dp)
                tailPath.lineTo(cxTail, bodyRect.bottom + tailH)
                tailPath.lineTo(cxTail + tailHalfW, bodyRect.bottom - 1.5f * dp)
            }
            tailPath.close()
            bubblePath.op(tailPath, Path.Op.UNION)
            cachedPathW = bodyWidthPx
            cachedPathH = bodyHeightPx
            cachedPathTailX = cxTail
            cachedPathTailOnTop = tailOnTop
            cachedPathDp = dp
        }

        canvas.drawPath(bubblePath, bubbleFillPaint)
        canvas.drawPath(bubblePath, bubbleStrokePaint)

        canvas.save()
        canvas.translate(bodyRect.left + (bodyRect.width() - layout.width) / 2f, bodyRect.top + padV)
        layout.draw(canvas)
        canvas.restore()
    }
}
