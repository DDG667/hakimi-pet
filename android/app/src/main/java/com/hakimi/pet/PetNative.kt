package com.hakimi.pet

import java.nio.ByteBuffer

object PetNative {
    init {
        System.loadLibrary("hakimi_android")
    }

    @JvmStatic external fun nativeInit(
        filesDir: String,
        density: Float,
        usableWpx: Int,
        usableHpx: Int,
        langTag: String,
    ): Boolean

    @JvmStatic external fun nativeShutdown()
    @JvmStatic external fun nativeSetScreenSize(usableWpx: Int, usableHpx: Int)
    @JvmStatic external fun nativeTick(): Int
    @JvmStatic external fun nativeFrameInfo(): IntArray
    @JvmStatic external fun nativeRenderPixels(buf: ByteBuffer): Boolean
    @JvmStatic external fun nativePointerDown(x: Float, y: Float): Int
    @JvmStatic external fun nativePointerMove(x: Float, y: Float)
    @JvmStatic external fun nativeDragMove(dx: Float, dy: Float)
    @JvmStatic external fun nativeBeginDrag()
    @JvmStatic external fun nativeEndDrag()
    @JvmStatic external fun nativePointerUp(x: Float, y: Float)
    @JvmStatic external fun nativePointerCancel()
    @JvmStatic external fun nativeLongPress()
    @JvmStatic external fun nativeScroll(dy: Float)
    @JvmStatic external fun nativeOutsideTouch()
    @JvmStatic external fun nativeSetMediaPlaying(playing: Boolean)
    @JvmStatic external fun nativeSetClipboardResult(kind: Int, text: String, cancelled: Boolean)
}
