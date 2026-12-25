package dev.cplus.hakimi.pet.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import dev.cplus.hakimi.pet.R
import dev.cplus.hakimi.pet.core.AppStrings
import dev.cplus.hakimi.pet.core.FrameSnapshot
import dev.cplus.hakimi.pet.core.HakimiNative
import dev.cplus.hakimi.pet.core.PetPreferences
import dev.cplus.hakimi.pet.ui.MainActivity
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class FloatingPetService : Service() {

    companion object {
        const val CHANNEL_ID = "hakimi_pet_overlay"
        const val NOTIFICATION_ID = 1001
        private const val EXTRA_STARTED_AS_FGS = "started_as_fgs"

        private val _isRunning = MutableStateFlow(false)
        val isRunning: StateFlow<Boolean> = _isRunning.asStateFlow()

        const val ACTION_START = "dev.cplus.hakimi.pet.action.START"
        const val ACTION_STOP = "dev.cplus.hakimi.pet.action.STOP"
        const val ACTION_TOGGLE_STEALTH = "dev.cplus.hakimi.pet.action.TOGGLE_STEALTH"
        const val ACTION_RANDOM_POSE = "dev.cplus.hakimi.pet.action.RANDOM_POSE"
        const val ACTION_RESET_POSITION = "dev.cplus.hakimi.pet.action.RESET_POSITION"
        const val ACTION_REFRESH = "dev.cplus.hakimi.pet.action.REFRESH"

        fun start(context: Context): Boolean {
            if (!Settings.canDrawOverlays(context)) return false
            val intent = Intent(context, FloatingPetService::class.java).apply {
                action = ACTION_START
            }
            return runCatching {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    intent.putExtra(EXTRA_STARTED_AS_FGS, true)
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
                true
            }.getOrDefault(false)
        }

        fun sendAction(context: Context, action: String) {
            if (!_isRunning.value) return
            val intent = Intent(context, FloatingPetService::class.java).apply {
                this.action = action
            }
            runCatching {
                context.startService(intent)
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, FloatingPetService::class.java))
        }
    }

    private lateinit var windowManager: WindowManager
    private var overlayView: PetOverlayView? = null
    private var layoutParams: WindowManager.LayoutParams? = null
    private var bubbleView: PetBubbleOverlayView? = null
    private var bubbleLayoutParams: WindowManager.LayoutParams? = null
    private var lastSnapshot: FrameSnapshot? = null
    private val handler = Handler(Looper.getMainLooper())
    private var lastTickMs = System.currentTimeMillis()
    private var running = false
    private var screenOn = true
    private var foregroundStarted = false
    private var screenReceiverRegistered = false
    private var lastNotifLang: String? = null

    private val screenReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            when (intent?.action) {
                Intent.ACTION_SCREEN_OFF -> {
                    screenOn = false
                    handler.removeCallbacks(tickRunnable)
                }
                Intent.ACTION_SCREEN_ON -> {
                    screenOn = true
                    if (running) {
                        lastTickMs = System.currentTimeMillis()
                        handler.removeCallbacks(tickRunnable)
                        handler.post(tickRunnable)
                    }
                }
            }
        }
    }

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!running || !screenOn) return
            val now = System.currentTimeMillis()
            val dt = (now - lastTickMs).coerceAtLeast(0L)
            lastTickMs = now
            val snap = HakimiNative.tick(dt)
            applySnapshot(snap)
            handler.postDelayed(this, snap.nextDelayMs.coerceIn(16L, 450L))
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
        screenOn = runCatching {
            val pm = getSystemService(POWER_SERVICE) as PowerManager
            pm.isInteractive
        }.getOrDefault(true)
        createNotificationChannel()
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_SCREEN_ON)
        }
        runCatching {
            ContextCompat.registerReceiver(
                this,
                screenReceiver,
                filter,
                ContextCompat.RECEIVER_NOT_EXPORTED,
            )
            screenReceiverRegistered = true
        }
    }

    private fun tryStartForeground(): Boolean {
        if (foregroundStarted) return true
        val started = try {
            startForeground(NOTIFICATION_ID, buildNotification())
            true
        } catch (e: SecurityException) {
            false
        } catch (e: RuntimeException) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                e is android.app.ForegroundServiceStartNotAllowedException
            ) {
                false
            } else {
                throw e
            }
        }
        if (started) {
            foregroundStarted = true
        }
        return started
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val startedAsFgs = intent?.getBooleanExtra(EXTRA_STARTED_AS_FGS, false) == true
        if (!Settings.canDrawOverlays(this)) {
            if (startedAsFgs && !foregroundStarted) {
                runCatching { tryStartForeground() }
            }
            _isRunning.value = false
            PetPreferences.setServiceActive(this, false)
            stopSelf()
            return START_NOT_STICKY
        }

        if (intent?.action == ACTION_STOP) {
            if (startedAsFgs && !foregroundStarted) {
                runCatching { tryStartForeground() }
            }
            _isRunning.value = false
            PetPreferences.setServiceActive(this, false)
            stopSelf()
            return START_NOT_STICKY
        }

        val initial = HakimiNative.ensureInitialized(this)
        if (lastSnapshot == null) {
            lastSnapshot = initial
        }
        if (!tryStartForeground()) {
            _isRunning.value = false
            PetPreferences.setServiceActive(this, false)
            stopSelf()
            return START_NOT_STICKY
        }
        if (!ensureOverlayAttached()) {
            _isRunning.value = false
            return START_NOT_STICKY
        }
        _isRunning.value = true
        PetPreferences.setServiceActive(this, true)

        when (intent?.action) {
            ACTION_TOGGLE_STEALTH -> {
                applySnapshot(HakimiNative.onPointerEvent(HakimiNative.POINTER_TOGGLE_STEALTH))
            }
            ACTION_RANDOM_POSE -> {
                applySnapshot(HakimiNative.onPointerEvent(HakimiNative.POINTER_RANDOM_POSE))
            }
            ACTION_RESET_POSITION -> {
                val (defX, defY) = defaultPosition()
                val (clampedX, clampedY) = clampToVisibleScreen(defX, defY)
                PetPreferences.setOverlayPosition(this, clampedX, clampedY)
                layoutParams?.let { lp ->
                    lp.x = clampedX
                    lp.y = clampedY
                    overlayView?.let { v ->
                        runCatching { windowManager.updateViewLayout(v, lp) }
                    }
                    syncBubbleWindow(lastSnapshot)
                }
            }
            ACTION_REFRESH -> {
                val snap = HakimiNative.tick(0L)
                applySnapshot(snap)
                clampOverlayPosition(persist = false)
                syncBubbleWindow(lastSnapshot)
                if (snap.language != lastNotifLang) {
                    val nm = getSystemService(NotificationManager::class.java)
                    runCatching { nm.notify(NOTIFICATION_ID, buildNotification()) }
                }
            }
            else -> {
                applySnapshot(initial)
            }
        }

        if (!running) {
            running = true
            lastTickMs = System.currentTimeMillis()
            if (screenOn) {
                handler.postDelayed(tickRunnable, initial.nextDelayMs.coerceIn(16L, 450L))
            }
        }
        return START_STICKY
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        clampOverlayPosition(persist = false)
        syncBubbleWindow(lastSnapshot)
        bubbleView?.invalidate()
    }

    override fun onDestroy() {
        running = false
        foregroundStarted = false
        _isRunning.value = false
        handler.removeCallbacks(tickRunnable)
        if (screenReceiverRegistered) {
            runCatching { unregisterReceiver(screenReceiver) }
            screenReceiverRegistered = false
        }
        bubbleView?.let {
            runCatching { windowManager.removeView(it) }
        }
        bubbleView = null
        bubbleLayoutParams = null
        overlayView?.let {
            runCatching { windowManager.removeView(it) }
        }
        overlayView = null
        layoutParams = null
        lastSnapshot = null
        PetPreferences.setServiceActive(this, false)
        super.onDestroy()
    }

    private fun screenVisibleRect(): Rect {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val metrics = windowManager.currentWindowMetrics
            val bounds = metrics.bounds
            val insets = metrics.windowInsets.getInsetsIgnoringVisibility(
                WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
            )
            val left = bounds.left + insets.left
            val top = bounds.top + insets.top
            val right = (bounds.right - insets.right).coerceAtLeast(left + 1)
            val bottom = (bounds.bottom - insets.bottom).coerceAtLeast(top + 1)
            Rect(left, top, right, bottom)
        } else {
            val dm = resources.displayMetrics
            Rect(0, 0, dm.widthPixels, dm.heightPixels)
        }
    }

    private fun estimatedOverlaySizePx(): Pair<Int, Int> {
        val scale = lastSnapshot?.scale ?: 1.0f
        val dp = resources.displayMetrics.density
        val sizePx = (128f * scale.coerceIn(0.6f, 1.8f) * dp).toInt() + (12 * dp).toInt()
        return sizePx to sizePx
    }

    private fun clampToVisibleScreen(x: Int, y: Int): Pair<Int, Int> {
        val rect = screenVisibleRect()
        val (viewW, viewH) = estimatedOverlaySizePx()
        val maxX = (rect.right - viewW).coerceAtLeast(rect.left)
        val maxY = (rect.bottom - viewH).coerceAtLeast(rect.top)
        return x.coerceIn(rect.left, maxX) to y.coerceIn(rect.top, maxY)
    }

    private fun clampOverlayPosition(persist: Boolean) {
        val lp = layoutParams ?: return
        val view = overlayView ?: return
        val (clampedX, clampedY) = clampToVisibleScreen(lp.x, lp.y)
        if (clampedX != lp.x || clampedY != lp.y) {
            lp.x = clampedX
            lp.y = clampedY
            if (persist) {
                PetPreferences.setOverlayPosition(this, lp.x, lp.y)
            }
            runCatching { windowManager.updateViewLayout(view, lp) }
            syncBubbleWindow(lastSnapshot)
        }
    }

    private fun defaultPosition(): Pair<Int, Int> {
        val rect = screenVisibleRect()
        val (viewW, viewH) = estimatedOverlaySizePx()
        val margin = (16 * resources.displayMetrics.density).toInt()
        val bottomMargin = (88 * resources.displayMetrics.density).toInt()
        val x = (rect.right - viewW - margin).coerceAtLeast(rect.left)
        val y = (rect.bottom - viewH - bottomMargin).coerceAtLeast(rect.top)
        return x to y
    }

    private fun ensureOverlayAttached(): Boolean {
        if (overlayView != null) return true
        val (defX, defY) = defaultPosition()
        val (savedX, savedY) = PetPreferences.getOverlayPosition(this, defX, defY)
        val (initX, initY) = clampToVisibleScreen(savedX, savedY)

        val view = PetOverlayView(
            context = this,
            onMoveBy = { dx, dy ->
                layoutParams?.let { lp ->
                    val (nx, ny) = clampToVisibleScreen(lp.x + dx, lp.y + dy)
                    lp.x = nx
                    lp.y = ny
                    overlayView?.let { v ->
                        runCatching { windowManager.updateViewLayout(v, lp) }
                    }
                    syncBubbleWindow(lastSnapshot)
                }
            },
            onDragEnded = {
                layoutParams?.let { lp ->
                    PetPreferences.setOverlayPosition(this, lp.x, lp.y)
                }
            },
            onSnapshotChanged = { snap -> applySnapshot(snap) },
        )

        val lp = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = initX
            y = initY
        }

        val attachOk = runCatching { windowManager.addView(view, lp) }.isSuccess
        if (!attachOk) {
            PetPreferences.setServiceActive(this, false)
            stopSelf()
            return false
        }
        overlayView = view
        layoutParams = lp

        if (bubbleView == null) {
            val bView = PetBubbleOverlayView(this).apply {
                visibility = View.GONE
            }
            val bLp = WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                    WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT,
            ).apply {
                gravity = Gravity.TOP or Gravity.START
                x = initX
                y = initY
            }
            val bubbleAttachOk = runCatching { windowManager.addView(bView, bLp) }.isSuccess
            if (bubbleAttachOk) {
                bubbleView = bView
                bubbleLayoutParams = bLp
            }
        }
        return true
    }

    private fun syncBubbleWindow(snapshot: FrameSnapshot?) {
        val bView = bubbleView ?: return
        val bLp = bubbleLayoutParams ?: return
        val petLp = layoutParams ?: return
        val text = snapshot?.bubbleText
        if (snapshot == null || snapshot.stealth || text.isNullOrBlank() || snapshot.bubbleAlpha <= 0.02f) {
            if (bView.visibility != View.GONE) {
                bView.visibility = View.GONE
                bView.updateBubble(null, "normal", 0f, 0f, false, 120)
            }
            return
        }

        val dp = resources.displayMetrics.density
        val rect = screenVisibleRect()
        val (petW, petH) = estimatedOverlaySizePx()
        val margin = (8 * dp).toInt()
        val maxBubbleW = (rect.width() - margin * 2).coerceAtLeast(120)
        val (bw, bh) = bView.measureBubble(text, maxBubbleW)

        val petCenterX = petLp.x + petW / 2
        val minBx = rect.left + margin
        val maxBx = (rect.right - bw - margin).coerceAtLeast(minBx)
        val bx = (petCenterX - bw / 2).coerceIn(minBx, maxBx)
        val avatarSize = (128f * snapshot.scale.coerceIn(0.6f, 1.8f) * dp).toInt()
        val avatarTop = petLp.y + (petH - avatarSize) / 2
        val avatarBottom = avatarTop + avatarSize
        val gap = (4 * dp).toInt()
        val aboveY = avatarTop - bh - gap
        val minBy = rect.top + margin
        val maxBy = (rect.bottom - bh - margin).coerceAtLeast(minBy)
        val tailOnTop = aboveY < minBy
        val by = if (!tailOnTop) {
            aboveY
        } else {
            (avatarBottom + gap).coerceAtMost(maxBy)
        }
        val tailCenterX = (petCenterX - bx).toFloat()

        bView.updateBubble(
            text = text,
            style = snapshot.bubbleStyle,
            alpha = snapshot.bubbleAlpha,
            tailCenterX = tailCenterX,
            tailOnTop = tailOnTop,
            maxWidthPx = maxBubbleW,
        )
        if (bView.visibility != View.VISIBLE) {
            bView.visibility = View.VISIBLE
        }
        if (bLp.x != bx || bLp.y != by || bLp.width != bw || bLp.height != bh) {
            bLp.x = bx
            bLp.y = by
            bLp.width = bw
            bLp.height = bh
            runCatching { windowManager.updateViewLayout(bView, bLp) }
        }
    }

    private fun sameVisualSnapshot(a: FrameSnapshot?, b: FrameSnapshot): Boolean {
        if (a == null) return false
        return a.mood == b.mood &&
            a.spriteKey == b.spriteKey &&
            a.variantIndex == b.variantIndex &&
            a.packId == b.packId &&
            a.packRevision == b.packRevision &&
            a.floatOffsetY == b.floatOffsetY &&
            a.scaleX == b.scaleX &&
            a.scaleY == b.scaleY &&
            a.tiltRad == b.tiltRad &&
            a.opacity == b.opacity &&
            a.scale == b.scale &&
            a.stealth == b.stealth &&
            a.dragging == b.dragging &&
            a.aiThinking == b.aiThinking &&
            a.bubbleText == b.bubbleText &&
            a.bubbleStyle == b.bubbleStyle &&
            a.bubbleAlpha == b.bubbleAlpha
    }

    private fun applySnapshot(snapshot: FrameSnapshot) {
        val prev = lastSnapshot
        lastSnapshot = snapshot
        if (sameVisualSnapshot(prev, snapshot)) return
        overlayView?.updateSnapshot(snapshot)
        syncBubbleWindow(snapshot)
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notification_channel_name),
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = getString(R.string.notification_channel_desc)
                setShowBadge(false)
            }
            val nm = getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(): Notification {
        val langCode = lastSnapshot?.language
        lastNotifLang = langCode
        val s = AppStrings.forCode(langCode)
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stealthIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, FloatingPetService::class.java).apply { action = ACTION_TOGGLE_STEALTH },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stopIntent = PendingIntent.getService(
            this,
            2,
            Intent(this, FloatingPetService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_hakimi)
            .setContentTitle(s.appTitle)
            .setContentText(s.notifRunningText)
            .setOngoing(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setContentIntent(openIntent)
            .addAction(0, s.notifStealthWake, stealthIntent)
            .addAction(0, s.notifStop, stopIntent)
            .build()
    }
}
