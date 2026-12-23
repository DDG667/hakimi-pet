package dev.cplus.hakimi.pet.core

import android.content.Context

object PetPreferences {
    private const val PREF_NAME = "hakimi_pet_shell"
    private const val KEY_AUTO_START = "auto_start_on_boot"
    private const val KEY_OVERLAY_X = "overlay_x"
    private const val KEY_OVERLAY_Y = "overlay_y"
    private const val KEY_SERVICE_ACTIVE = "service_active"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)

    fun isAutoStartEnabled(context: Context): Boolean =
        prefs(context).getBoolean(KEY_AUTO_START, false)

    fun setAutoStartEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_AUTO_START, enabled).apply()
    }

    fun getOverlayPosition(context: Context, defaultX: Int, defaultY: Int): Pair<Int, Int> {
        val p = prefs(context)
        return p.getInt(KEY_OVERLAY_X, defaultX) to p.getInt(KEY_OVERLAY_Y, defaultY)
    }

    fun setOverlayPosition(context: Context, x: Int, y: Int) {
        prefs(context).edit()
            .putInt(KEY_OVERLAY_X, x)
            .putInt(KEY_OVERLAY_Y, y)
            .apply()
    }

    fun isServiceActive(context: Context): Boolean =
        prefs(context).getBoolean(KEY_SERVICE_ACTIVE, false)

    fun setServiceActive(context: Context, active: Boolean) {
        prefs(context).edit().putBoolean(KEY_SERVICE_ACTIVE, active).apply()
    }
}
