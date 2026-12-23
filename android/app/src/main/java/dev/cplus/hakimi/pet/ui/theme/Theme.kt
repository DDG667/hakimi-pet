package dev.cplus.hakimi.pet.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val TokyoNightScheme = darkColorScheme(
    primary = Color(0xFF7AA2F7),
    onPrimary = Color(0xFF1A1B26),
    secondary = Color(0xFFBB9AF7),
    onSecondary = Color(0xFF1A1B26),
    tertiary = Color(0xFF9ECE6A),
    background = Color(0xFF1A1B26),
    onBackground = Color(0xFFC0CAF5),
    surface = Color(0xFF24283B),
    onSurface = Color(0xFFC0CAF5),
    surfaceVariant = Color(0xFF292E42),
    onSurfaceVariant = Color(0xFFA9B1D6),
    error = Color(0xFFF7768E),
    onError = Color(0xFF1A1B26),
)

@Composable
fun HakimiPetTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = TokyoNightScheme,
        content = content,
    )
}
