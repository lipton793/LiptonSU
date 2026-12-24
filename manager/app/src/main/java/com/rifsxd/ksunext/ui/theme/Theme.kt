package com.rifsxd.ksunext.ui.theme

import android.os.Build
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

enum class UiThemeStyle(val preferenceValue: String) {
    MATERIAL_3_EXPRESSIVE("material3_expressive"),
    LIQUID_GLASS("liquid_glass"),
    MIUI("miui");

    companion object {
        fun fromPreference(value: String?): UiThemeStyle =
            entries.firstOrNull { it.preferenceValue == value } ?: MATERIAL_3_EXPRESSIVE
    }
}

private val ExpressiveDark = darkColorScheme(
    primary = Color(0xFF8CD7FF), secondary = Color(0xFF8DE4D5), tertiary = Color(0xFFFFB8D2),
    background = Color(0xFF10131A), surface = Color(0xFF171B24), surfaceVariant = Color(0xFF303542)
)
private val ExpressiveLight = lightColorScheme(
    primary = Color(0xFF006A91), secondary = Color(0xFF006B5F), tertiary = Color(0xFF8A4F69),
    background = Color(0xFFF8F7FC), surface = Color(0xFFF8F7FC), surfaceVariant = Color(0xFFE2E2EC)
)

// Neutral optical glass base
private val GlassDarkBase = darkColorScheme(
    primary = Color(0xFFA6D8FF),
    onPrimary = Color(0xFF003249),
    primaryContainer = Color(0xFF16435C),
    onPrimaryContainer = Color(0xFFD5EEFF),
    secondary = Color(0xFFA4E4D8),
    tertiary = Color(0xFFD5C4FF),
    background = Color(0xFF070A10),
    surface = Color(0xFF121822),
    surfaceVariant = Color(0xFF232C38),
    surfaceContainerLowest = Color(0xFF0A0E15),
    surfaceContainerLow = Color(0xFF111720),
    surfaceContainer = Color(0xFF161E2A),
    surfaceContainerHigh = Color(0xFF1C2634),
    surfaceContainerHighest = Color(0xFF232F40),
    onBackground = Color(0xFFF1F4F9),
    onSurface = Color(0xFFF1F4F9),
    onSurfaceVariant = Color(0xFFB4C0CF),
    outline = Color(0xFF4B5868),
    outlineVariant = Color(0xFF2B3543)
)

private val GlassLightBase = lightColorScheme(
    primary = Color(0xFF0D6E9E),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFD3ECFF),
    onPrimaryContainer = Color(0xFF002133),
    secondary = Color(0xFF176F69),
    tertiary = Color(0xFF65558E),
    background = Color(0xFFEAF0F7),
    surface = Color(0xFFF6F9FC),
    surfaceVariant = Color(0xFFDCE5EE),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFF3F7FB),
    surfaceContainer = Color(0xFFECF2F8),
    surfaceContainerHigh = Color(0xFFE4ECF4),
    surfaceContainerHighest = Color(0xFFDCE6F0),
    onBackground = Color(0xFF111822),
    onSurface = Color(0xFF111822),
    onSurfaceVariant = Color(0xFF4E5D6E),
    outline = Color(0xFF7D8C9C),
    outlineVariant = Color(0xFFC9D5E1)
)

// Authentic MIUI 14 / HyperOS neutral canvas
private val MiuiDarkBase = darkColorScheme(
    primary = Color(0xFF0D84FF),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFF11355C),
    onPrimaryContainer = Color(0xFFD4E7FF),
    secondary = Color(0xFF66B2FF),
    tertiary = Color(0xFFFFB77C),
    background = Color(0xFF000000),
    surface = Color(0xFF171719),
    surfaceVariant = Color(0xFF242428),
    surfaceContainerLowest = Color(0xFF000000),
    surfaceContainerLow = Color(0xFF141416),
    surfaceContainer = Color(0xFF171719),
    surfaceContainerHigh = Color(0xFF202024),
    surfaceContainerHighest = Color(0xFF28282D),
    onBackground = Color(0xFFFFFFFF),
    onSurface = Color(0xFFF2F2F7),
    onSurfaceVariant = Color(0xFF8E8E93),
    outline = Color(0xFF3A3A3C),
    outlineVariant = Color(0xFF2C2C2E)
)

private val MiuiLightBase = lightColorScheme(
    primary = Color(0xFF0D84FF),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFE3F0FF),
    onPrimaryContainer = Color(0xFF002B5C),
    secondary = Color(0xFF2E7CF6),
    tertiary = Color(0xFFD97724),
    background = Color(0xFFF4F5F8),
    surface = Color(0xFFFFFFFF),
    surfaceVariant = Color(0xFFE9EAEF),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFF8F9FB),
    surfaceContainer = Color(0xFFFFFFFF),
    surfaceContainerHigh = Color(0xFFEEF0F4),
    surfaceContainerHighest = Color(0xFFE5E7ED),
    onBackground = Color(0xFF000000),
    onSurface = Color(0xFF141414),
    onSurfaceVariant = Color(0xFF737378),
    outline = Color(0xFFC7C7CC),
    outlineVariant = Color(0xFFE5E5EA)
)

fun Color.blend(other: Color, ratio: Float): Color {
    val inverse = 1f - ratio
    return Color(
        red * inverse + other.red * ratio,
        green * inverse + other.green * ratio,
        blue * inverse + other.blue * ratio,
        alpha
    )
}

private fun ColorScheme.withDynamicAccents(dyn: ColorScheme, tintSurfaces: Boolean, darkTheme: Boolean): ColorScheme {
    val base = copy(
        primary = dyn.primary,
        onPrimary = dyn.onPrimary,
        primaryContainer = dyn.primaryContainer,
        onPrimaryContainer = dyn.onPrimaryContainer,
        inversePrimary = dyn.inversePrimary,
        secondary = dyn.secondary,
        onSecondary = dyn.onSecondary,
        secondaryContainer = dyn.secondaryContainer,
        onSecondaryContainer = dyn.onSecondaryContainer,
        tertiary = dyn.tertiary,
        onTertiary = dyn.onTertiary,
        tertiaryContainer = dyn.tertiaryContainer,
        onTertiaryContainer = dyn.onTertiaryContainer,
    )
    return if (!tintSurfaces) base else {
        val ratio = if (darkTheme) 0.10f else 0.08f
        base.copy(
            background = background.blend(dyn.primary, ratio * 0.6f),
            surface = surface.blend(dyn.primary, ratio),
            surfaceContainer = surfaceContainer.blend(dyn.primary, ratio),
            surfaceContainerHigh = surfaceContainerHigh.blend(dyn.primary, ratio * 1.15f),
            outline = outline.blend(dyn.primary, 0.16f)
        )
    }
}

@Composable
fun KernelSUTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    dynamicColor: Boolean = true,
    amoledMode: Boolean = false,
    style: UiThemeStyle = UiThemeStyle.MATERIAL_3_EXPRESSIVE,
    customization: UiCustomizationConfig = LocalUiCustomization.current,
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val resolvedDark = when (customization.themeMode) {
        ThemeDarkMode.SYSTEM -> darkTheme
        ThemeDarkMode.DARK -> true
        ThemeDarkMode.LIGHT -> false
    }

    val accentScheme: ColorScheme? = when {
        customization.accentPreset != AccentPreset.MONET ->
            customization.accentPreset.toColorScheme(resolvedDark)
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (resolvedDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        else -> null
    }

    val baseScheme = when (style) {
        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> {
            val fallback = if (resolvedDark) ExpressiveDark else ExpressiveLight
            if (customization.accentPreset != AccentPreset.MONET && accentScheme != null) {
                fallback.withDynamicAccents(accentScheme, tintSurfaces = true, darkTheme = resolvedDark)
            } else {
                accentScheme ?: fallback
            }
        }
        UiThemeStyle.LIQUID_GLASS -> {
            val base = if (resolvedDark) GlassDarkBase else GlassLightBase
            if (accentScheme != null) base.withDynamicAccents(accentScheme, tintSurfaces = true, darkTheme = resolvedDark)
            else base
        }
        UiThemeStyle.MIUI -> {
            val base = if (resolvedDark) MiuiDarkBase else MiuiLightBase
            if (accentScheme != null) base.withDynamicAccents(accentScheme, tintSurfaces = false, darkTheme = resolvedDark)
            else base
        }
    }

    val colorScheme = if (amoledMode && resolvedDark) {
        baseScheme.copy(
            background = Color.Black,
            surface = if (style == UiThemeStyle.MIUI) Color(0xFF141416) else Color.Black,
            surfaceContainerLowest = Color.Black,
            surfaceContainerLow = baseScheme.surfaceContainerLow.blend(Color.Black, 0.72f),
            surfaceContainer = baseScheme.surfaceContainer.blend(Color.Black, 0.72f),
            surfaceContainerHigh = baseScheme.surfaceContainerHigh.blend(Color.Black, 0.72f),
            surfaceContainerHighest = baseScheme.surfaceContainerHighest.blend(Color.Black, 0.72f)
        )
    } else baseScheme

    val customRadius = customization.cornerRadiusDp
    val shapes = if (customRadius in 8..36) {
        val r = customRadius
        Shapes(
            extraSmall = RoundedCornerShape((r * 0.45f).toInt().coerceAtLeast(6).dp),
            small = RoundedCornerShape((r * 0.70f).toInt().coerceAtLeast(8).dp),
            medium = RoundedCornerShape(r.dp),
            large = RoundedCornerShape((r + 4).coerceAtMost(38).dp),
            extraLarge = RoundedCornerShape((r + 10).coerceAtMost(42).dp)
        )
    } else when (style) {
        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> Shapes(
            extraSmall = RoundedCornerShape(12.dp),
            small = RoundedCornerShape(18.dp),
            medium = RoundedCornerShape(24.dp),
            large = RoundedCornerShape(30.dp),
            extraLarge = RoundedCornerShape(36.dp)
        )
        UiThemeStyle.LIQUID_GLASS -> Shapes(
            extraSmall = RoundedCornerShape(14.dp),
            small = RoundedCornerShape(20.dp),
            medium = RoundedCornerShape(26.dp),
            large = RoundedCornerShape(30.dp),
            extraLarge = RoundedCornerShape(38.dp)
        )
        UiThemeStyle.MIUI -> Shapes(
            extraSmall = RoundedCornerShape(8.dp),
            small = RoundedCornerShape(12.dp),
            medium = RoundedCornerShape(18.dp),
            large = RoundedCornerShape(20.dp),
            extraLarge = RoundedCornerShape(24.dp)
        )
    }

    SystemBarStyle(darkMode = resolvedDark)
    val typography = when (style) {
        UiThemeStyle.MIUI -> Typography.copy(
            titleLarge = Typography.titleLarge.copy(fontSize = 24.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.2).sp),
            titleMedium = Typography.titleMedium.copy(fontSize = 16.sp, fontWeight = FontWeight.Medium, letterSpacing = 0.sp),
            bodyLarge = Typography.bodyLarge.copy(fontSize = 15.sp, letterSpacing = 0.sp),
            bodyMedium = Typography.bodyMedium.copy(fontSize = 14.sp, letterSpacing = 0.sp)
        )
        UiThemeStyle.LIQUID_GLASS -> Typography.copy(
            titleLarge = Typography.titleLarge.copy(fontWeight = FontWeight.Normal, letterSpacing = 0.2.sp),
            titleMedium = Typography.titleMedium.copy(fontWeight = FontWeight.Medium, letterSpacing = 0.1.sp)
        )
        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> Typography.copy(
            titleLarge = Typography.titleLarge.copy(fontWeight = FontWeight.Black),
            headlineSmall = Typography.headlineSmall.copy(fontWeight = FontWeight.Bold)
        )
    }
    CompositionLocalProvider(
        LocalUiThemeStyle provides style,
        LocalUiCustomization provides customization
    ) {
        MaterialTheme(colorScheme = colorScheme, typography = typography, shapes = shapes, content = content)
    }
}

@Composable
private fun SystemBarStyle(
    darkMode: Boolean,
    statusBarScrim: Color = Color.Transparent,
    navigationBarScrim: Color = Color.Transparent,
) {
    val context = LocalContext.current
    val activity = context as ComponentActivity
    SideEffect {
        activity.enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.auto(statusBarScrim.toArgb(), statusBarScrim.toArgb()) { darkMode },
            navigationBarStyle = if (darkMode) SystemBarStyle.dark(navigationBarScrim.toArgb())
                else SystemBarStyle.light(navigationBarScrim.toArgb(), navigationBarScrim.toArgb())
        )
        (activity as? com.rifsxd.ksunext.ui.MainActivity)?.enforceMaxRefreshRate()
    }
}
