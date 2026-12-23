package dev.cplus.hakimi.pet.receiver

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.provider.Settings
import dev.cplus.hakimi.pet.core.PetPreferences
import dev.cplus.hakimi.pet.service.FloatingPetService

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action == Intent.ACTION_BOOT_COMPLETED || action == Intent.ACTION_MY_PACKAGE_REPLACED) {
            if (PetPreferences.isAutoStartEnabled(context) && Settings.canDrawOverlays(context)) {
                FloatingPetService.start(context)
            }
        }
    }
}
