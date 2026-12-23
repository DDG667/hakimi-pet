package dev.cplus.hakimi.pet.ui.theme

import android.app.Activity
import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat

private val TokyoNightDarkScheme = darkColorScheme(
    primary = Color(0xFF7AA2F7),
    onPrimary = Color(0xFF161822),
    primaryContainer = Color(0xFF2D3D6B),
    onPrimaryContainer = Color(0xFFDCE6FF),
    secondary = Color(0xFFBB9AF7),
    onSecondary = Color(0xFF161822),
    secondaryContainer = Color(0xFF33294D),
    onSecondaryContainer = Color(0xFFE7DAFF),
    tertiary = Color(0xFF9ECE6A),
    onTertiary = Color(0xFF161822),
    background = Color(0xFF161822),
    onBackground = Color(0xFFE6ECFF),
    surface = Color(0xFF1E2233),
    onSurface = Color(0xFFE6ECFF),
    surfaceVariant = Color(0xFF282E44),
    onSurfaceVariant = Color(0xFF9AA5CE),
    outline = Color(0xFF4F5A80),
    outlineVariant = Color(0xFF3B4261),
    error = Color(0xFFF7768E),
    onError = Color(0xFF161822),
    errorContainer = Color(0xFF3A1E2B),
    onErrorContainer = Color(0xFFFFD9DF),
)

private val TokyoNightLightScheme = lightColorScheme(
    primary = Color(0xFF3B66C4),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFDCE6FF),
    onPrimaryContainer = Color(0xFF13264F),
    secondary = Color(0xFF6F4EB3),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFEBE0FF),
    onSecondaryContainer = Color(0xFF27134A),
    tertiary = Color(0xFF426A27),
    onTertiary = Color(0xFFFFFFFF),
    background = Color(0xFFF8F9FF),
    onBackground = Color(0xFF191B24),
    surface = Color(0xFFF2F4FC),
    onSurface = Color(0xFF191B24),
    surfaceVariant = Color(0xFFE3E7F5),
    onSurfaceVariant = Color(0xFF464D68),
    outline = Color(0xFF747C98),
    outlineVariant = Color(0xFFC5CBE0),
    error = Color(0xFFBA1A1A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
)

@Composable
fun HakimiPetTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    dynamicColor: Boolean = true,
    content: @Composable () -> Unit,
) {
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val context = LocalContext.current
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> TokyoNightDarkScheme
        else -> TokyoNightLightScheme
    }

    val view = LocalView.current
    if (!view.isInEditMode) {
        SideEffect {
            val window = (view.context as? Activity)?.window ?: return@SideEffect
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = !darkTheme
            controller.isAppearanceLightNavigationBars = !darkTheme
        }
    }

    MaterialTheme(
        colorScheme = colorScheme,
        content = content,
    )
}
