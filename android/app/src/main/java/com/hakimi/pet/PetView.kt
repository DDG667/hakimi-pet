package com.hakimi.pet

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.hypot

class PetView(
    context: Context,
    private val onRequestTick: () -> Unit,
) : View(context) {

    private var bitmap: Bitmap? = null
    private var directBuf: ByteBuffer? = null
    private var scale: Float = 1f
    private var frameW = 0
    private var frameH = 0

    private var activePointerId = -1
    private var gestureMode = 0
    private var dragging = false
    private var longPressed = false
    private var downRawX = 0f
    private var downRawY = 0f
    private var lastRawX = 0f
    private var lastRawY = 0f
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()

    private val longPressRunnable = Runnable {
        if (gestureMode == 1 && !dragging && !longPressed) {
            longPressed = true
            PetNative.nativeLongPress()
            onRequestTick()
        }
    }

    init {
        setLayerType(LAYER_TYPE_HARDWARE, null)
    }

    /** Pushes the latest Rust frame into the bitmap. Returns true when buffers were reallocated. */
    fun updateFrame(meta: IntArray): Boolean {
        val physW = meta[0]
        val physH = meta[1]
        val flags = meta[4]
        val scaleMilli = meta[5]
        if (scaleMilli > 0) {
            scale = scaleMilli / 1000f
        }
        val hidden = (flags and 1) != 0 || PetBridge.inputDialogOpen
        visibility = if (hidden) View.INVISIBLE else View.VISIBLE
        if (physW <= 0 || physH <= 0) return false

        var reallocated = false
        if (physW != frameW || physH != frameH || bitmap == null || directBuf == null) {
            frameW = physW
            frameH = physH
            bitmap = Bitmap.createBitmap(physW, physH, Bitmap.Config.ARGB_8888)
            directBuf = ByteBuffer.allocateDirect(physW * physH * 4)
                .order(ByteOrder.nativeOrder())
            reallocated = true
        }
        if (!hidden) {
            val buf = directBuf
            val bmp = bitmap
            if (buf != null && bmp != null) {
                buf.clear()
                if (PetNative.nativeRenderPixels(buf)) {
                    buf.rewind()
                    bmp.copyPixelsFromBuffer(buf)
                    invalidate()
                }
            }
        }
        return reallocated
    }

    override fun onDraw(canvas: Canvas) {
        val bmp = bitmap ?: return
        canvas.drawBitmap(bmp, 0f, 0f, null)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                activePointerId = event.getPointerId(0)
                gestureMode = 0
                dragging = false
                longPressed = false
                downRawX = event.rawX
                downRawY = event.rawY
                lastRawX = event.rawX
                lastRawY = event.rawY
                val lx = event.x / scale
                val ly = event.y / scale
                gestureMode = PetNative.nativePointerDown(lx, ly)
                removeCallbacks(longPressRunnable)
                if (gestureMode == 1) {
                    postDelayed(longPressRunnable, 500L)
                }
                invalidate()
                onRequestTick()
                return true
            }

            MotionEvent.ACTION_MOVE -> {
                if (event.getPointerId(event.actionIndex) != activePointerId) return true
                if (longPressed) return true

                val rawX = event.rawX
                val rawY = event.rawY
                when (gestureMode) {
                    1 -> {
                        if (!dragging) {
                            val moved = hypot(rawX - downRawX, rawY - downRawY)
                            if (moved > touchSlop) {
                                removeCallbacks(longPressRunnable)
                                dragging = true
                                PetNative.nativeBeginDrag()
                                lastRawX = rawX
                                lastRawY = rawY
                                onRequestTick()
                            }
                        } else {
                            val dx = (rawX - lastRawX) / scale
                            val dy = (rawY - lastRawY) / scale
                            lastRawX = rawX
                            lastRawY = rawY
                            PetNative.nativeDragMove(dx, dy)
                            onRequestTick()
                        }
                    }

                    2 -> {
                        val dy = (lastRawY - rawY) / scale
                        lastRawY = rawY
                        lastRawX = rawX
                        if (dy != 0f) {
                            PetNative.nativeScroll(dy)
                            onRequestTick()
                        }
                    }

                    3 -> {
                        lastRawX = rawX
                        lastRawY = rawY
                        PetNative.nativePointerMove(event.x / scale, event.y / scale)
                        onRequestTick()
                    }

                    else -> {
                        lastRawX = rawX
                        lastRawY = rawY
                    }
                }
                return true
            }

            MotionEvent.ACTION_UP -> {
                removeCallbacks(longPressRunnable)
                if (longPressed) {
                    longPressed = false
                    gestureMode = 0
                    dragging = false
                    return true
                }
                if (dragging) {
                    dragging = false
                    PetNative.nativeEndDrag()
                    onRequestTick()
                } else if (gestureMode == 1 || gestureMode == 2 || gestureMode == 3) {
                    PetNative.nativePointerUp(event.x / scale, event.y / scale)
                    onRequestTick()
                }
                gestureMode = 0
                return true
            }

            MotionEvent.ACTION_CANCEL -> {
                removeCallbacks(longPressRunnable)
                if (dragging || gestureMode == 1 || gestureMode == 2 || gestureMode == 3) {
                    PetNative.nativePointerCancel()
                    onRequestTick()
                }
                dragging = false
                longPressed = false
                gestureMode = 0
                return true
            }

            MotionEvent.ACTION_OUTSIDE -> {
                PetNative.nativeOutsideTouch()
                onRequestTick()
                return true
            }
        }
        return super.onTouchEvent(event)
    }
}
