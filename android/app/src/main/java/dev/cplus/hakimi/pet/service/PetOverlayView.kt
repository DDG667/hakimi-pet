package dev.cplus.hakimi.pet.service

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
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
    private val onSnapshotChanged: (FrameSnapshot) -> Unit,
) : View(context) {

    private val dp = resources.displayMetrics.density
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()
    private val handler = Handler(Looper.getMainLooper())

    private var snapshot: FrameSnapshot? = null
    private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

    private var downRawX = 0f
    private var downRawY = 0f
    private var lastRawX = 0f
    private var lastRawY = 0f
    private var lastTapMs = 0L
    private var isDragging = false

    private val longPressRunnable = Runnable {
        if (!isDragging) {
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
        val avatarPx = (128f * scale.coerceIn(0.6f, 1.8f) * dp).toInt()
        val sizePx = avatarPx + (12 * dp).toInt()
        return sizePx to sizePx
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

        val avatarSize = 128f * snap.scale.coerceIn(0.6f, 1.8f) * dp
        val avatarLeft = (w - avatarSize) / 2f
        val avatarTop = (h - avatarSize) / 2f + snap.floatOffsetY * dp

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
                handler.removeCallbacks(longPressRunnable)
                handler.postDelayed(longPressRunnable, 220L)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val totalDist = hypot(
                    (event.rawX - downRawX).toDouble(),
                    (event.rawY - downRawY).toDouble(),
                ).toFloat()
                if (!isDragging && totalDist > touchSlop) {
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

    override fun onDetachedFromWindow() {
        handler.removeCallbacks(longPressRunnable)
        isDragging = false
        super.onDetachedFromWindow()
    }
}
