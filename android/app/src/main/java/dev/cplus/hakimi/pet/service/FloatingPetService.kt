package dev.cplus.hakimi.pet.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import androidx.core.app.NotificationCompat
import dev.cplus.hakimi.pet.R
import dev.cplus.hakimi.pet.core.AppStrings
import dev.cplus.hakimi.pet.core.FrameSnapshot
import dev.cplus.hakimi.pet.core.HakimiNative
import dev.cplus.hakimi.pet.core.PetPreferences
import dev.cplus.hakimi.pet.ui.MainActivity

class FloatingPetService : Service() {

    companion object {
        const val CHANNEL_ID = "hakimi_pet_overlay"
        const val NOTIFICATION_ID = 1001

        const val ACTION_START = "dev.cplus.hakimi.pet.action.START"
        const val ACTION_STOP = "dev.cplus.hakimi.pet.action.STOP"
        const val ACTION_TOGGLE_STEALTH = "dev.cplus.hakimi.pet.action.TOGGLE_STEALTH"
        const val ACTION_RANDOM_POSE = "dev.cplus.hakimi.pet.action.RANDOM_POSE"
        const val ACTION_RESET_POSITION = "dev.cplus.hakimi.pet.action.RESET_POSITION"
        const val ACTION_REFRESH = "dev.cplus.hakimi.pet.action.REFRESH"

        fun start(context: Context) {
            if (!Settings.canDrawOverlays(context)) return
            val intent = Intent(context, FloatingPetService::class.java).apply {
                action = ACTION_START
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun sendAction(context: Context, action: String) {
            if (!PetPreferences.isServiceActive(context)) return
            val intent = Intent(context, FloatingPetService::class.java).apply {
                this.action = action
            }
            context.startService(intent)
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, FloatingPetService::class.java))
        }
    }

    private lateinit var windowManager: WindowManager
    private var overlayView: PetOverlayView? = null
    private var layoutParams: WindowManager.LayoutParams? = null
    private val handler = Handler(Looper.getMainLooper())
    private var lastTickMs = System.currentTimeMillis()
    private var running = false

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!running) return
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
        createNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!Settings.canDrawOverlays(this)) {
            PetPreferences.setServiceActive(this, false)
            stopSelf()
            return START_NOT_STICKY
        }

        when (intent?.action) {
            ACTION_STOP -> {
                PetPreferences.setServiceActive(this, false)
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_TOGGLE_STEALTH -> {
                ensureOverlayAttached()
                applySnapshot(HakimiNative.onPointerEvent(HakimiNative.POINTER_TOGGLE_STEALTH))
                return START_STICKY
            }
            ACTION_RANDOM_POSE -> {
                ensureOverlayAttached()
                applySnapshot(HakimiNative.onPointerEvent(HakimiNative.POINTER_RANDOM_POSE))
                return START_STICKY
            }
            ACTION_RESET_POSITION -> {
                ensureOverlayAttached()
                val (defX, defY) = defaultPosition()
                PetPreferences.setOverlayPosition(this, defX, defY)
                layoutParams?.let { lp ->
                    lp.x = defX
                    lp.y = defY
                    overlayView?.let { windowManager.updateViewLayout(it, lp) }
                }
                return START_STICKY
            }
            ACTION_REFRESH -> {
                ensureOverlayAttached()
                applySnapshot(HakimiNative.tick(0L))
                val nm = getSystemService(NotificationManager::class.java)
                nm.notify(NOTIFICATION_ID, buildNotification())
                return START_STICKY
            }
        }

        startForeground(NOTIFICATION_ID, buildNotification())
        val initial = HakimiNative.ensureInitialized(this)
        ensureOverlayAttached()
        applySnapshot(initial)
        PetPreferences.setServiceActive(this, true)

        if (!running) {
            running = true
            lastTickMs = System.currentTimeMillis()
            handler.postDelayed(tickRunnable, initial.nextDelayMs.coerceIn(16L, 450L))
        }
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
        handler.removeCallbacks(tickRunnable)
        overlayView?.let {
            runCatching { windowManager.removeView(it) }
        }
        overlayView = null
        layoutParams = null
        PetPreferences.setServiceActive(this, false)
        super.onDestroy()
    }

    private fun defaultPosition(): Pair<Int, Int> {
        val dm = resources.displayMetrics
        val x = (dm.widthPixels - (220 * dm.density).toInt()).coerceAtLeast(16)
        val y = (dm.heightPixels - (320 * dm.density).toInt()).coerceAtLeast(80)
        return x to y
    }

    private fun ensureOverlayAttached() {
        if (overlayView != null) return
        val (defX, defY) = defaultPosition()
        val (savedX, savedY) = PetPreferences.getOverlayPosition(this, defX, defY)

        val view = PetOverlayView(
            context = this,
            onMoveBy = { dx, dy ->
                layoutParams?.let { lp ->
                    val dm = resources.displayMetrics
                    lp.x = (lp.x + dx).coerceIn(-60, dm.widthPixels - 80)
                    lp.y = (lp.y + dy).coerceIn(0, dm.heightPixels - 80)
                    overlayView?.let { v ->
                        runCatching { windowManager.updateViewLayout(v, lp) }
                    }
                }
            },
            onDragEnded = {
                layoutParams?.let { lp ->
                    PetPreferences.setOverlayPosition(this, lp.x, lp.y)
                }
            },
            onOpenChat = {
                val i = Intent(this, MainActivity::class.java).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                    putExtra(MainActivity.EXTRA_INITIAL_TAB, 1)
                }
                startActivity(i)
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
            x = savedX
            y = savedY
        }

        overlayView = view
        layoutParams = lp
        windowManager.addView(view, lp)
    }

    private fun applySnapshot(snapshot: FrameSnapshot) {
        overlayView?.updateSnapshot(snapshot)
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
        val langCode = runCatching { HakimiNative.getConfig().language }.getOrNull()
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
            .setSmallIcon(R.mipmap.ic_launcher)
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
