package com.rifsxd.ksunext.ui.theme

import android.content.SharedPreferences
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import kotlinx.coroutines.delay

// Natural 120Hz S-curve (gentle 0-velocity start so Frame 1 never teleports, long silky cushion into rest)
val SmoothDecelerateEasing = CubicBezierEasing(0.20f, 0.0f, 0.0f, 1.0f)

enum class ThemeDarkMode(val pref: String) {
    SYSTEM("system"),
    DARK("dark"),
    LIGHT("light");

    companion object {
        fun fromPref(v: String?): ThemeDarkMode = entries.firstOrNull { it.pref == v } ?: SYSTEM
    }
}

enum class AccentPreset(
    val pref: String,
    val swatchColor: Color,
    val darkPrimary: Color,
    val lightPrimary: Color,
    val darkSecondary: Color,
    val lightSecondary: Color,
    val darkTertiary: Color,
    val lightTertiary: Color
) {
    MONET(
        "monet", Color(0xFF7CC8FF),
        Color(0xFF8CD7FF), Color(0xFF006A91),
        Color(0xFF8DE4D5), Color(0xFF006B5F),
        Color(0xFFFFB8D2), Color(0xFF8A4F69)
    ),
    GYOKURO_EMERALD(
        "gyokuro", Color(0xFF25B86F),
        Color(0xFF5EE8A0), Color(0xFF137A46),
        Color(0xFF89DEC2), Color(0xFF1B6C56),
        Color(0xFF9AD8FF), Color(0xFF226488)
    ),
    HYPER_BLUE(
        "hyper_blue", Color(0xFF0D84FF),
        Color(0xFF72B7FF), Color(0xFF0062CC),
        Color(0xFF8AC8FF), Color(0xFF1E6AD4),
        Color(0xFFB5A8FF), Color(0xFF5948B5)
    ),
    SAKURA_CORAL(
        "sakura", Color(0xFFFF5C8A),
        Color(0xFFFF9AB6), Color(0xFFB81E52),
        Color(0xFFFFB3C6), Color(0xFF9C3859),
        Color(0xFFFFC999), Color(0xFF94531A)
    ),
    ROYAL_VIOLET(
        "violet", Color(0xFF8B5CF6),
        Color(0xFFC4B0FF), Color(0xFF6336CC),
        Color(0xFFD5C4FF), Color(0xFF5D4B8A),
        Color(0xFFFFAFD8), Color(0xFF8C3D6B)
    ),
    CYBER_CYAN(
        "cyan", Color(0xFF06B6D4),
        Color(0xFF67E8F9), Color(0xFF00758C),
        Color(0xFF8CEAE3), Color(0xFF0F6D68),
        Color(0xFFA7C7FF), Color(0xFF2B5EA8)
    ),
    AMBER_GOLD(
        "amber", Color(0xFFF59E0B),
        Color(0xFFFFCA6B), Color(0xFF965A00),
        Color(0xFFF4D19B), Color(0xFF7A5923),
        Color(0xFFFFA896), Color(0xFF963D2A)
    ),
    CRIMSON_RED(
        "crimson", Color(0xFFEF4444),
        Color(0xFFFF9999), Color(0xFFB32020),
        Color(0xFFFFB3AC), Color(0xFF8F3832),
        Color(0xFFFFCC91), Color(0xFF8A581B)
    );

    fun toColorScheme(dark: Boolean): ColorScheme {
        return if (dark) {
            val p = darkPrimary
            val s = darkSecondary
            val t = darkTertiary
            darkColorScheme(
                primary = p,
                onPrimary = Color(0xFF071A12).blend(p, 0.18f),
                primaryContainer = Color(0xFF141922).blend(p, 0.32f),
                onPrimaryContainer = Color.White.blend(p, 0.25f),
                secondary = s,
                onSecondary = Color(0xFF0A1717),
                secondaryContainer = Color(0xFF161C24).blend(s, 0.26f),
                onSecondaryContainer = Color.White.blend(s, 0.22f),
                tertiary = t,
                onTertiary = Color(0xFF1A0F18),
                tertiaryContainer = Color(0xFF1B1722).blend(t, 0.28f),
                onTertiaryContainer = Color.White.blend(t, 0.22f)
            )
        } else {
            val p = lightPrimary
            val s = lightSecondary
            val t = lightTertiary
            lightColorScheme(
                primary = p,
                onPrimary = Color.White,
                primaryContainer = Color.White.blend(p, 0.18f),
                onPrimaryContainer = Color(0xFF09111A).blend(p, 0.38f),
                secondary = s,
                onSecondary = Color.White,
                secondaryContainer = Color.White.blend(s, 0.16f),
                onSecondaryContainer = Color(0xFF0A1418).blend(s, 0.35f),
                tertiary = t,
                onTertiary = Color.White,
                tertiaryContainer = Color.White.blend(t, 0.16f),
                onTertiaryContainer = Color(0xFF140D18).blend(t, 0.35f)
            )
        }
    }

    companion object {
        fun fromPref(v: String?): AccentPreset = entries.firstOrNull { it.pref == v } ?: MONET
    }
}

enum class PageTransitionStyle(val pref: String) {
    SPRING_SLIDE("spring_slide"),
    SHARED_AXIS_Z("shared_axis_z"),
    LIQUID_FLOAT("liquid_float"),
    CUBE_3D("cube_3d"),
    VERTICAL_CASCADE("vertical_cascade"),
    INSTANT("instant");

    companion object {
        fun fromPref(v: String?): PageTransitionStyle = entries.firstOrNull { it.pref == v } ?: SPRING_SLIDE
    }
}

enum class CardEntranceStyle(val pref: String) {
    SPRING_CASCADE("spring_cascade"),
    SCALE_POP("scale_pop"),
    LATERAL_GLIDE("lateral_glide"),
    TILT_3D("tilt_3d"),
    NONE("none");

    companion object {
        fun fromPref(v: String?): CardEntranceStyle = entries.firstOrNull { it.pref == v } ?: SPRING_CASCADE
    }
}

enum class SplashAnimationStyle(val pref: String) {
    PULSE_GLOW("pulse_glow"),
    LIQUID_RIPPLE("liquid_ripple"),
    CLASSIC_SPIN("classic_spin"),
    NONE("none");

    companion object {
        fun fromPref(v: String?): SplashAnimationStyle = entries.firstOrNull { it.pref == v } ?: PULSE_GLOW
    }
}

enum class DockStyle(val pref: String) {
    THEME_DEFAULT("theme_default"),
    COMPACT_PILL("compact_pill"),
    FLOATING_EXPANDED("floating_expanded"),
    DOCKED_BAR("docked_bar");

    companion object {
        fun fromPref(v: String?): DockStyle = entries.firstOrNull { it.pref == v } ?: THEME_DEFAULT
    }
}

data class UiCustomizationConfig(
    val themeMode: ThemeDarkMode = ThemeDarkMode.SYSTEM,
    val accentPreset: AccentPreset = AccentPreset.MONET,
    val pageTransition: PageTransitionStyle = PageTransitionStyle.SPRING_SLIDE,
    val cardEntrance: CardEntranceStyle = CardEntranceStyle.SPRING_CASCADE,
    val splashStyle: SplashAnimationStyle = SplashAnimationStyle.PULSE_GLOW,
    val dockStyle: DockStyle = DockStyle.THEME_DEFAULT,
    val animSpeed: Float = 1.0f,
    val pressBounce: Boolean = true,
    val heroPulse: Boolean = true,
    val hapticsEnabled: Boolean = true,
    val cornerRadiusDp: Int = -1,
    val glassBlurDp: Int = 22,
    val customTitle: String = "",
    val replayToken: Int = 0
) {
    fun scaledDuration(baseMs: Int): Int {
        val factor = animSpeed.coerceIn(0.5f, 1.8f)
        return (baseMs / factor).toInt().coerceAtLeast(50)
    }

    fun save(prefs: SharedPreferences) {
        prefs.edit()
            .putString("cust_theme_mode", themeMode.pref)
            .putString("cust_accent_preset", accentPreset.pref)
            .putString("cust_page_transition", pageTransition.pref)
            .putString("cust_card_entrance", cardEntrance.pref)
            .putString("cust_splash_style", splashStyle.pref)
            .putString("cust_dock_style", dockStyle.pref)
            .putFloat("cust_anim_speed", animSpeed)
            .putBoolean("cust_press_bounce", pressBounce)
            .putBoolean("cust_hero_pulse", heroPulse)
            .putBoolean("cust_haptics", hapticsEnabled)
            .putInt("cust_corner_radius", cornerRadiusDp)
            .putInt("cust_glass_blur", glassBlurDp)
            .putString("cust_custom_title", customTitle)
            .apply()
    }

    companion object {
        fun load(prefs: SharedPreferences): UiCustomizationConfig {
            return UiCustomizationConfig(
                themeMode = ThemeDarkMode.fromPref(prefs.getString("cust_theme_mode", null)),
                accentPreset = AccentPreset.fromPref(prefs.getString("cust_accent_preset", null)),
                pageTransition = PageTransitionStyle.fromPref(prefs.getString("cust_page_transition", null)),
                cardEntrance = CardEntranceStyle.fromPref(prefs.getString("cust_card_entrance", null)),
                splashStyle = SplashAnimationStyle.fromPref(prefs.getString("cust_splash_style", null)),
                dockStyle = DockStyle.fromPref(prefs.getString("cust_dock_style", null)),
                animSpeed = prefs.getFloat("cust_anim_speed", 1.0f).coerceIn(0.5f, 1.8f),
                pressBounce = prefs.getBoolean("cust_press_bounce", true),
                heroPulse = prefs.getBoolean("cust_hero_pulse", true),
                hapticsEnabled = prefs.getBoolean("cust_haptics", true),
                cornerRadiusDp = prefs.getInt("cust_corner_radius", -1),
                glassBlurDp = prefs.getInt("cust_glass_blur", 22).coerceIn(10, 42),
                customTitle = prefs.getString("cust_custom_title", "") ?: ""
            )
        }
    }
}

val LocalUiCustomization = staticCompositionLocalOf { UiCustomizationConfig() }
val LocalUpdateUiCustomization = staticCompositionLocalOf<((UiCustomizationConfig) -> UiCustomizationConfig) -> Unit> { {} }

/**
 * 120Hz-tuned tactile spring press feedback.
 * Reads scaleState.value ONLY inside graphicsLayer (Draw/RenderNode phase -> 0 recompositions)
 * and uses high stiffness so response is immediate within a single 8.3ms frame.
 */
fun Modifier.interactiveBounce(
    enabled: Boolean = true,
    pressedScale: Float = 0.965f,
    hapticOnDown: Boolean = false
): Modifier = composed {
    val cfg = LocalUiCustomization.current
    if (!enabled || !cfg.pressBounce) return@composed this

    var pressed by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    val scaleState = animateFloatAsState(
        targetValue = if (pressed) pressedScale else 1f,
        animationSpec = spring(
            dampingRatio = 0.68f,
            stiffness = 680f
        ),
        label = "interactiveBounce120Hz"
    )

    this
        .graphicsLayer {
            val s = scaleState.value
            scaleX = s
            scaleY = s
        }
        .pointerInput(cfg.hapticsEnabled, hapticOnDown) {
            awaitEachGesture {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val anyPressed = event.changes.any { it.pressed }
                    if (anyPressed && !pressed) {
                        pressed = true
                        if (hapticOnDown && cfg.hapticsEnabled && event.changes.any { it.changedToDownIgnoreConsumed() }) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                    } else if (!anyPressed && pressed) {
                        pressed = false
                        break
                    }
                    if (!anyPressed) break
                }
            }
        }
}

/**
 * Pure RenderNode / Draw-phase entrance choreography (ZERO recompositions!).
 * `progress.value` is read strictly inside `graphicsLayer`, never during composition,
 * and applied selectively to top-level hero/section containers (never per LazyColumn scroll item).
 */
fun Modifier.animatedCardEntrance(index: Int = 0): Modifier = composed {
    val cfg = LocalUiCustomization.current
    val style = cfg.cardEntrance
    if (style == CardEntranceStyle.NONE) return@composed this

    val progress = remember(style, cfg.replayToken) { Animatable(0f) }

    LaunchedEffect(style, cfg.replayToken) {
        progress.snapTo(0f)
        val staggerMs = ((index.coerceIn(0, 6)) * cfg.scaledDuration(18)).toLong()
        if (staggerMs > 0L) delay(staggerMs)
        when (style) {
            CardEntranceStyle.SPRING_CASCADE, CardEntranceStyle.SCALE_POP -> {
                progress.animateTo(
                    targetValue = 1f,
                    animationSpec = spring(
                        dampingRatio = 0.78f,
                        stiffness = 460f * cfg.animSpeed.coerceIn(0.6f, 1.6f)
                    )
                )
            }
            else -> {
                progress.animateTo(
                    targetValue = 1f,
                    animationSpec = tween(
                        durationMillis = cfg.scaledDuration(220),
                        easing = SmoothDecelerateEasing
                    )
                )
            }
        }
    }

    this.graphicsLayer {
        val p = progress.value
        alpha = p.coerceIn(0f, 1f)
        when (style) {
            CardEntranceStyle.SPRING_CASCADE -> {
                translationY = (1f - p) * 22f * density
                val s = 0.965f + 0.035f * p
                scaleX = s
                scaleY = s
            }
            CardEntranceStyle.SCALE_POP -> {
                val s = 0.88f + 0.12f * p
                scaleX = s
                scaleY = s
            }
            CardEntranceStyle.LATERAL_GLIDE -> {
                translationX = (1f - p) * 28f * density
            }
            CardEntranceStyle.TILT_3D -> {
                cameraDistance = 14f * density
                rotationX = (1f - p) * 14f
                translationY = (1f - p) * 14f * density
            }
            CardEntranceStyle.NONE -> Unit
        }
    }
}

/**
 * Clean 120Hz single-transition rolling metric number (no multi-step delay loop stutter!).
 */
@Composable
fun AnimatedMetricNumber(
    target: Int,
    fontSize: TextUnit,
    fontWeight: FontWeight,
    color: Color,
    style: TextStyle = TextStyle.Default
) {
    val cfg = LocalUiCustomization.current
    if (!cfg.heroPulse) {
        Text(
            text = target.toString(),
            fontSize = fontSize,
            fontWeight = fontWeight,
            color = color,
            style = style
        )
        return
    }

    AnimatedContent(
        targetState = target to cfg.replayToken,
        transitionSpec = {
            val dur = cfg.scaledDuration(210)
            (slideInVertically(tween(dur, easing = SmoothDecelerateEasing)) { it / 2 } +
                fadeIn(tween(dur))) togetherWith
                (slideOutVertically(tween(dur, easing = SmoothDecelerateEasing)) { -it / 2 } +
                    fadeOut(tween((dur * 0.75f).toInt())))
        },
        label = "metricNumberRoll120Hz"
    ) { (num, _) ->
        Text(
            text = num.toString(),
            fontSize = fontSize,
            fontWeight = fontWeight,
            color = color,
            style = style
        )
    }
}
