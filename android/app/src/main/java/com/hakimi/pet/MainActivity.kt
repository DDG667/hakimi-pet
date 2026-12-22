package com.hakimi.pet

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView

class MainActivity : Activity() {

    companion object {
        const val PREFS = "hakimi_prefs"
        const val KEY_AUTOSTART = "autostart"
        private const val REQ_NOTIFICATIONS = 100
    }

    private lateinit var statusView: TextView
    private lateinit var startButton: Button
    private lateinit var stopButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        PetBridge.init(applicationContext)

        val density = resources.displayMetrics.density
        fun dp(v: Int) = (v * density).toInt()
        fun color(hex: String) = Color.parseColor(hex)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(22), dp(28), dp(22), dp(28))
            setBackgroundColor(color("#1A1D2C"))
        }

        val title = TextView(this).apply {
            text = "🐾 哈基米桌宠"
            textSize = 26f
            setTextColor(color("#E6ECFF"))
        }
        val subtitle = TextView(this).apply {
            text = "Android Beta · v0.5.10 · 悬浮窗桌宠"
            textSize = 13f
            setTextColor(color("#9AA5CE"))
            setPadding(0, dp(4), 0, dp(18))
        }

        val statusCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(14), dp(16), dp(14))
            background = GradientDrawable().apply {
                setColor(color("#24283B"))
                cornerRadius = dp(16).toFloat()
                setStroke(dp(1), Color.parseColor("#3A4A78"))
            }
        }
        statusView = TextView(this).apply {
            textSize = 14f
            setTextColor(color("#E6ECFF"))
            setLineSpacing(0f, 1.15f)
        }
        statusCard.addView(statusView)
        root.addView(
            statusCard,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ),
        )

        fun makeButton(label: String, bg: String, fg: String): Button {
            return Button(this).apply {
                text = label
                textSize = 15f
                isAllCaps = false
                setTextColor(color(fg))
                background = GradientDrawable().apply {
                    setColor(color(bg))
                    cornerRadius = dp(14).toFloat()
                }
                setPadding(dp(12), dp(12), dp(12), dp(12))
            }
        }

        startButton = makeButton("开启桌宠", "#7AA2F7", "#1A1D2C")
        stopButton = makeButton("停止桌宠", "#24283B", "#E6ECFF")
        val permissionButton = makeButton("悬浮窗权限设置", "#24283B", "#7AA2F7")

        fun lp(): LinearLayout.LayoutParams =
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(12) }

        root.addView(startButton, lp())
        root.addView(stopButton, lp())
        root.addView(permissionButton, lp())

        val prefs = getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val autoSwitch = Switch(this).apply {
            text = "开机自动启动"
            textSize = 15f
            setTextColor(color("#E6ECFF"))
            isChecked = prefs.getBoolean(KEY_AUTOSTART, false)
            setPadding(0, dp(10), 0, 0)
        }
        autoSwitch.setOnCheckedChangeListener { _, checked ->
            prefs.edit().putBoolean(KEY_AUTOSTART, checked).apply()
        }
        root.addView(autoSwitch, lp())

        val hint = TextView(this).apply {
            text = "手势说明\n" +
                "• 点击宠物：戳一戳（随机表情 / 温度 / 内存 / 音乐气泡）\n" +
                "• 拖动宠物：移动到屏幕任意位置\n" +
                "• 长按宠物：打开菜单 / 从睡眠模式唤醒\n" +
                "• 菜单与设置：语言、缩放、透明度、番茄钟、硬件监控、AI 伙伴等\n" +
                "• AI 粘贴：点击对应按钮后弹出输入框（自动预填剪贴板，可编辑确认）"
            textSize = 13f
            setTextColor(color("#9AA5CE"))
            setLineSpacing(0f, 1.15f)
            setPadding(0, dp(20), 0, 0)
        }
        root.addView(hint)

        val scroll = ScrollView(this).apply {
            setBackgroundColor(color("#1A1D2C"))
            addView(root)
            setOnApplyWindowInsetsListener { v, insets ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    val bars = insets.getInsets(android.view.WindowInsets.Type.systemBars())
                    v.setPadding(0, bars.top, 0, bars.bottom)
                } else {
                    @Suppress("DEPRECATION")
                    v.setPadding(0, insets.systemWindowInsetTop, 0, insets.systemWindowInsetBottom)
                }
                insets
            }
        }
        setContentView(scroll)

        startButton.setOnClickListener { onStartClicked() }
        stopButton.setOnClickListener { onStopClicked() }
        permissionButton.setOnClickListener { openOverlaySettings() }
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
    }

    private fun refreshStatus() {
        val overlay = Settings.canDrawOverlays(this)
        val notif = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
        val running = PetBridge.serviceActive
        statusView.text = buildString {
            append("悬浮窗权限：")
            append(if (overlay) "已授予 ✅" else "未授予 ❌")
            append("\n通知权限：")
            append(if (notif) "已授予 ✅" else "未授予（可选）")
            append("\n桌宠服务：")
            append(if (running) "运行中 🐾" else "未运行")
        }
    }

    private fun openOverlaySettings() {
        try {
            val intent = Intent(
                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                Uri.parse("package:$packageName"),
            )
            startActivity(intent)
        } catch (_: Throwable) {
        }
    }

    private fun onStartClicked() {
        if (!Settings.canDrawOverlays(this)) {
            openOverlaySettings()
            return
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIFICATIONS)
        }
        val intent = Intent(this, PetService::class.java).setAction(PetService.ACTION_START)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                startForegroundService(intent)
            } else {
                startService(intent)
            }
        } catch (_: Throwable) {
        }
    }

    private fun onStopClicked() {
        try {
            val intent = Intent(this, PetService::class.java).setAction(PetService.ACTION_STOP)
            startService(intent)
        } catch (_: Throwable) {
            stopService(Intent(this, PetService::class.java))
        }
        PetBridge.serviceActive = false
        statusView.post { refreshStatus() }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_NOTIFICATIONS) {
            refreshStatus()
        }
    }
}
