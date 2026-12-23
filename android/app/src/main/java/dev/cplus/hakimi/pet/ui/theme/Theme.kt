package dev.cplus.hakimi.pet.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val TokyoNightScheme = darkColorScheme(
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
)

@Composable
fun HakimiPetTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = TokyoNightScheme,
        content = content,
    )
}
