package dev.cplus.hakimi.pet.service

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import dev.cplus.hakimi.pet.core.FrameSnapshot
import dev.cplus.hakimi.pet.core.HakimiNative
import kotlin.math.hypot

@SuppressLint("ViewConstructor")
class PetOverlayView(
    context: Context,
    private val onMoveBy: (dx: Int, dy: Int) -> Unit,
    private val onDragEnded: () -> Unit,
    private val onOpenChat: () -> Unit,
    private val onSnapshotChanged: (FrameSnapshot) -> Unit,
) : View(context) {

    private val density = resources.displayMetrics.density
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()
    private val handler = Handler(Looper.getMainLooper())

    private var snapshot: FrameSnapshot? = null
    private var lastBubbleRect = RectF()

    private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val bubbleFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#F024283B")
        style = Paint.Style.FILL
    }
    private val bubbleStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#7AA2F7")
        style = Paint.Style.STROKE
        strokeWidth = 1.8f * density
    }
    private val bubbleTailPath = Path()
    private val textPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#E6ECFF")
        textSize = TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_SP,
            15.5f,
            resources.displayMetrics,
        )
    }

    private var downRawX = 0f
    private var downRawY = 0f
    private var lastRawX = 0f
    private var lastRawY = 0f
    private var lastTapMs = 0L
    private var isDragging = false
    private var downOnBubble = false

    private val longPressRunnable = Runnable {
        if (!isDragging && !downOnBubble) {
            isDragging = true
            onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_DRAG_START))
        }
    }

    fun updateSnapshot(newSnapshot: FrameSnapshot) {
        snapshot = newSnapshot
        val desiredSize = computeWindowSizePx(newSnapshot.scale)
        if (measuredWidth != desiredSize.first || measuredHeight != desiredSize.second) {
            requestLayout()
        }
        invalidate()
    }

    fun computeWindowSizePx(scale: Float): Pair<Int, Int> {
        val avatarPx = (116f * scale.coerceIn(0.6f, 1.8f) * density).toInt()
        val widthPx = maxOf(avatarPx + (40 * density).toInt(), (268 * density).toInt())
        val heightPx = avatarPx + (136 * density).toInt()
        return widthPx to heightPx
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val scale = snapshot?.scale ?: 1.0f
        val (w, h) = computeWindowSizePx(scale)
        setMeasuredDimension(w, h)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val snap = snapshot ?: return
        val w = width.toFloat()
        val h = height.toFloat()

        val avatarSize = 116f * snap.scale.coerceIn(0.6f, 1.8f) * density
        val avatarLeft = (w - avatarSize) / 2f
        val avatarTop = h - avatarSize - 6f * density + snap.floatOffsetY * density

        // 1. Speech bubble (hidden in stealth mode), anchored right above avatar.
        lastBubbleRect.setEmpty()
        val bubbleText = snap.bubbleText
        if (!snap.stealth && !bubbleText.isNullOrBlank() && snap.bubbleAlpha > 0.02f) {
            val alpha = (snap.bubbleAlpha.coerceIn(0f, 1f) * 255).toInt()
            val padH = 14f * density
            val padV = 9f * density
            val tailH = 7f * density
            val tailHalfW = 7f * density
            val maxTextW = (w - padH * 2 - 12f * density).toInt().coerceAtLeast(80)
            val layout = StaticLayout.Builder.obtain(bubbleText, 0, bubbleText.length, textPaint, maxTextW)
                .setAlignment(Layout.Alignment.ALIGN_CENTER)
                .setLineSpacing(2f * density, 1.15f)
                .setMaxLines(4)
                .setEllipsize(TextUtils.TruncateAt.END)
                .build()
            val textW = (0 until layout.lineCount).maxOfOrNull { layout.getLineWidth(it) } ?: 0f
            val bw = (textW + padH * 2).coerceIn(72f * density, w - 8f * density)
            val bh = layout.height + padV * 2
            val bx = (w - bw) / 2f
            val by = (avatarTop - bh - 12f * density).coerceAtLeast(4f * density)
            val rect = RectF(bx, by, bx + bw, by + bh)
            lastBubbleRect.set(rect)

            bubbleFillPaint.alpha = (240 * snap.bubbleAlpha).toInt().coerceIn(0, 255)
            bubbleStrokePaint.color = when (snap.bubbleStyle) {
                "angry" -> Color.parseColor("#F7768E")
                "roast" -> Color.parseColor("#BB9AF7")
                else -> Color.parseColor("#7AA2F7")
            }
            bubbleStrokePaint.alpha = alpha
            textPaint.alpha = alpha

            val radius = 16f * density
            canvas.drawRoundRect(rect, radius, radius, bubbleFillPaint)
            canvas.drawRoundRect(rect, radius, radius, bubbleStrokePaint)

            // Downward pointer tail toward the avatar.
            val cxTail = w / 2f
            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.bottom - 1f * density)
            bubbleTailPath.lineTo(cxTail, rect.bottom + tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.bottom - 1f * density)
            bubbleTailPath.close()
            canvas.drawPath(bubbleTailPath, bubbleFillPaint)
            bubbleTailPath.reset()
            bubbleTailPath.moveTo(cxTail - tailHalfW, rect.bottom)
            bubbleTailPath.lineTo(cxTail, rect.bottom + tailH)
            bubbleTailPath.lineTo(cxTail + tailHalfW, rect.bottom)
            canvas.drawPath(bubbleTailPath, bubbleStrokePaint)

            canvas.save()
            canvas.translate(bx + (bw - maxTextW) / 2f, by + padV)
            layout.draw(canvas)
            canvas.restore()
        }

        // 2. Pet sprite.
        val bmp = HakimiNative.getSpriteBitmap(snap) ?: return
        val cx = avatarLeft + avatarSize / 2f
        val cy = avatarTop + avatarSize / 2f

        bitmapPaint.alpha = (snap.opacity.coerceIn(0.15f, 1f) * 255).toInt()
        canvas.save()
        canvas.translate(cx, cy)
        canvas.rotate(Math.toDegrees(snap.tiltRad.toDouble()).toFloat())
        canvas.scale(snap.scaleX, snap.scaleY)
        val dst = RectF(-avatarSize / 2f, -avatarSize / 2f, avatarSize / 2f, avatarSize / 2f)
        canvas.drawBitmap(bmp, null, dst, bitmapPaint)
        canvas.restore()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downRawX = event.rawX
                downRawY = event.rawY
                lastRawX = event.rawX
                lastRawY = event.rawY
                isDragging = false
                downOnBubble = !lastBubbleRect.isEmpty && lastBubbleRect.contains(event.x, event.y)
                handler.removeCallbacks(longPressRunnable)
                if (!downOnBubble) {
                    handler.postDelayed(longPressRunnable, 220L)
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val totalDist = hypot(
                    (event.rawX - downRawX).toDouble(),
                    (event.rawY - downRawY).toDouble(),
                ).toFloat()
                if (!isDragging && !downOnBubble && totalDist > touchSlop) {
                    handler.removeCallbacks(longPressRunnable)
                    isDragging = true
                    onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_DRAG_START))
                }
                if (isDragging) {
                    val dx = (event.rawX - lastRawX).toInt()
                    val dy = (event.rawY - lastRawY).toInt()
                    if (dx != 0 || dy != 0) {
                        lastRawX += dx
                        lastRawY += dy
                        onMoveBy(dx, dy)
                        onSnapshotChanged(
                            HakimiNative.onPointerEvent(
                                HakimiNative.POINTER_DRAG_MOVE,
                                dx.toFloat(),
                                dy.toFloat(),
                            )
                        )
                    }
                }
                return true
            }
            MotionEvent.ACTION_UP -> {
                handler.removeCallbacks(longPressRunnable)
                if (isDragging) {
                    isDragging = false
                    onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_DRAG_END))
                    onDragEnded()
                } else if (downOnBubble && snapshot?.stealth != true) {
                    onOpenChat()
                } else {
                    val now = System.currentTimeMillis()
                    if (now - lastTapMs <= 300L) {
                        lastTapMs = 0L
                        onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_TOGGLE_STEALTH))
                    } else {
                        lastTapMs = now
                        onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_POKE))
                    }
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                handler.removeCallbacks(longPressRunnable)
                if (isDragging) {
                    isDragging = false
                    onSnapshotChanged(HakimiNative.onPointerEvent(HakimiNative.POINTER_CANCEL))
                }
                return true
            }
        }
        return super.onTouchEvent(event)
    }
}
