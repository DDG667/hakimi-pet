package com.hakimi.pet

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.widget.Toast

/** Static callbacks invoked from the Rust core through JNI. */
object PetBridge {
    @Volatile
    private var appContext: Context? = null

    @Volatile
    var serviceActive: Boolean = false

    @Volatile
    var tickRequester: (() -> Unit)? = null

    @Volatile
    var inputDialogOpen: Boolean = false

    fun init(context: Context) {
        appContext = context.applicationContext
    }

    @JvmStatic
    fun readClipboardText(): String? {
        val ctx = appContext ?: return null
        val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return null
        return try {
            val clip = cm.primaryClip ?: return null
            if (clip.itemCount == 0) return null
            clip.getItemAt(0).coerceToText(ctx)?.toString()
        } catch (_: Throwable) {
            null
        }
    }

    @JvmStatic
    fun writeClipboard(text: String): Boolean {
        val ctx = appContext ?: return false
        val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return false
        return try {
            cm.setPrimaryClip(ClipData.newPlainText("hakimi-pet", text))
            true
        } catch (_: Throwable) {
            false
        }
    }

    @JvmStatic
    fun openUrl(url: String) {
        val ctx = appContext ?: return
        try {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            ctx.startActivity(intent)
        } catch (_: Throwable) {
        }
    }

    @JvmStatic
    fun notifyConfigPath(path: String) {
        val ctx = appContext ?: return
        Handler(Looper.getMainLooper()).post {
            Toast.makeText(ctx, "config: $path", Toast.LENGTH_LONG).show()
        }
    }

    @JvmStatic
    fun requestClipboardInput(kind: Int) {
        val ctx = appContext ?: return
        try {
            val intent = Intent(ctx, InputDialogActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                putExtra(InputDialogActivity.EXTRA_KIND, kind)
            }
            ctx.startActivity(intent)
        } catch (_: Throwable) {
            try {
                PetNative.nativeSetClipboardResult(kind, "", true)
            } catch (_: Throwable) {
            }
        }
    }

    @JvmStatic
    fun isAutostartEnabled(): Boolean {
        val ctx = appContext ?: return false
        return ctx.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE)
            .getBoolean(MainActivity.KEY_AUTOSTART, false)
    }

    @JvmStatic
    fun setAutostartEnabled(enabled: Boolean): Boolean {
        val ctx = appContext ?: return false
        return try {
            ctx.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE)
                .edit().putBoolean(MainActivity.KEY_AUTOSTART, enabled).apply()
            true
        } catch (_: Throwable) {
            false
        }
    }

    @JvmStatic
    fun stopPetService() {
        val ctx = appContext ?: return
        Handler(Looper.getMainLooper()).post {
            try {
                ctx.startService(
                    Intent(ctx, PetService::class.java).setAction(PetService.ACTION_STOP)
                )
            } catch (_: Throwable) {
            }
        }
    }
}
