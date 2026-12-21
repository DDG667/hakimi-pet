package com.hakimi.pet

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.WindowManager
import java.util.Locale

class PetService : Service() {

    companion object {
        const val ACTION_START = "com.hakimi.pet.action.START"
        const val ACTION_STOP = "com.hakimi.pet.action.STOP"
        const val CHANNEL_ID = "hakimi_pet_running"
        const val NOTIF_ID = 1001
    }

    private val handler = Handler(Looper.getMainLooper())
    private var windowManager: WindowManager? = null
    private var view: PetView? = null
    private var params: WindowManager.LayoutParams? = null
    private var started = false
    private var lastWindowKey = ""
    private var lastMediaPlaying = false
    private var foregroundStarted = false

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!started) return
            val delay = PetNative.nativeTick()
            val meta = PetNative.nativeFrameInfo()
            if (meta.size >= 7) {
                applyFrame(meta)
                if ((meta[4] and 8) != 0) {
                    stopSelf()
                    return
                }
            }
            handler.postDelayed(this, delay.toLong().coerceIn(16L, 1000L))
        }
    }

    private val mediaRunnable = object : Runnable {
        override fun run() {
            if (!started) return
            val am = getSystemService(Context.AUDIO_SERVICE) as? AudioManager
            val playing = try {
                am?.isMusicActive == true
            } catch (_: Throwable) {
                false
            }
            if (playing != lastMediaPlaying) {
                lastMediaPlaying = playing
                PetNative.nativeSetMediaPlaying(playing)
                requestTick()
            }
            handler.postDelayed(this, 1500L)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        PetBridge.init(applicationContext)
        windowManager = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        createNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_START -> {
                startForegroundCompat()
                if (!ensureStarted()) {
                    stopSelf()
                    return START_NOT_STICKY
                }
                return START_STICKY
            }
            else -> {
                if (!started) {
                    if (!Settings.canDrawOverlays(this)) {
                        stopSelf()
                        return START_NOT_STICKY
                    }
                    startForegroundCompat()
                    if (!ensureStarted()) {
                        stopSelf()
                        return START_NOT_STICKY
                    }
                }
                return START_STICKY
            }
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (started) {
            val (uw, uh) = computeUsablePixels()
            PetNative.nativeSetScreenSize(uw, uh)
            requestTick()
        }
    }

    override fun onDestroy() {
        started = false
        PetBridge.serviceActive = false
        PetBridge.tickRequester = null
        handler.removeCallbacksAndMessages(null)
        try {
            PetNative.nativeShutdown()
        } catch (_: Throwable) {
        }
        val v = view
        val wm = windowManager
        if (v != null && wm != null) {
            try {
                wm.removeView(v)
            } catch (_: Throwable) {
            }
        }
        view = null
        params = null
        super.onDestroy()
    }

    fun requestTick() {
        handler.removeCallbacks(tickRunnable)
        handler.post(tickRunnable)
    }

    private fun ensureStarted(): Boolean {
        if (started) return true
        if (!Settings.canDrawOverlays(this)) return false
        PetBridge.init(applicationContext)
        val (usableW, usableH) = computeUsablePixels()
        val density = resources.displayMetrics.density
        val lang = Locale.getDefault().toString()
        val ok = try {
            PetNative.nativeInit(filesDir.absolutePath, density, usableW, usableH, lang)
        } catch (t: Throwable) {
            false
        }
        if (!ok) return false

        val wm = windowManager ?: return false
        val petView = PetView(this) { requestTick() }
        val lp = WindowManager.LayoutParams(
            1,
            1,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
                WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = 0
            y = 0
        }
        try {
            wm.addView(petView, lp)
        } catch (t: Throwable) {
            try {
                PetNative.nativeShutdown()
            } catch (_: Throwable) {
            }
            return false
        }
        view = petView
        params = lp
        lastWindowKey = ""
        lastMediaPlaying = false
        started = true
        PetBridge.serviceActive = true
        PetBridge.tickRequester = { requestTick() }
        requestTick()
        handler.removeCallbacks(mediaRunnable)
        handler.postDelayed(mediaRunnable, 1500L)
        return true
    }

    private fun applyFrame(meta: IntArray) {
        val v = view ?: return
        val lp = params ?: return
        val wm = windowManager ?: return
        val physW = meta[0]
        val physH = meta[1]
        val winX = meta[2]
        val winY = meta[3]
        val reallocated = v.updateFrame(meta)
        if (physW <= 0 || physH <= 0) return
        val key = "$physW,$physH,$winX,$winY"
        if (key != lastWindowKey || reallocated) {
            lp.width = physW
            lp.height = physH
            lp.x = winX
            lp.y = winY
            try {
                wm.updateViewLayout(v, lp)
            } catch (_: Throwable) {
            }
            lastWindowKey = key
        }
    }

    private fun computeUsablePixels(): Pair<Int, Int> {
        val wm = windowManager ?: getSystemService(Context.WINDOW_SERVICE) as WindowManager
        val width: Int
        val height: Int
        val bottomInset: Int
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val metrics = wm.maximumWindowMetrics
            val bounds = metrics.bounds
            width = bounds.width()
            height = bounds.height()
            bottomInset = metrics.windowInsets
                .getInsets(android.view.WindowInsets.Type.navigationBars()).bottom
        } else {
            val dm = DisplayMetrics()
            @Suppress("DEPRECATION")
            wm.defaultDisplay.getRealMetrics(dm)
            width = dm.widthPixels
            height = dm.heightPixels
            val resId = resources.getIdentifier("navigation_bar_height", "dimen", "android")
            bottomInset = if (resId > 0) resources.getDimensionPixelSize(resId) else 0
        }
        val usableW = width.coerceAtLeast(1)
        val usableH = (height - bottomInset).coerceAtLeast(1)
        return usableW to usableH
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notification_channel_name),
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                setShowBadge(false)
            }
            nm.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        }
        val openPending = PendingIntent.getActivity(
            this,
            1,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = Intent(this, PetService::class.java).setAction(ACTION_STOP)
        val stopPending = PendingIntent.getService(
            this,
            2,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        return builder
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.notification_title))
            .setContentText(getString(R.string.notification_text))
            .setContentIntent(openPending)
            .setOngoing(true)
            .addAction(
                Notification.Action.Builder(
                    null,
                    getString(R.string.notification_stop),
                    stopPending,
                ).build()
            )
            .build()
    }

    private fun startForegroundCompat() {
        if (foregroundStarted) return
        val notification = buildNotification()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIF_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
        } else {
            startForeground(NOTIF_ID, notification)
        }
        foregroundStarted = true
    }
}
