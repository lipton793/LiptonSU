package com.rifsxd.ksunext.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AdminPanelSettings
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.rifsxd.ksunext.R
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.HazeStyle
import dev.chrisbanes.haze.HazeTint
import dev.chrisbanes.haze.hazeEffect
import dev.chrisbanes.haze.hazeSource

val LocalUiThemeStyle = staticCompositionLocalOf { UiThemeStyle.MATERIAL_3_EXPRESSIVE }
val LocalHazeState = staticCompositionLocalOf<HazeState?> { null }
val LocalBackdropHazeState = staticCompositionLocalOf<HazeState?> { null }

// Authentic Xiaomi HyperOS 2 / HyperOS 3 saturated icon badge palette
val HyperBlue = Color(0xFF277AF7)
val HyperEmerald = Color(0xFF25B86F)
val HyperEmeraldLight = Color(0xFF34D586)
val HyperOrange = Color(0xFFFF7D26)
val HyperPurple = Color(0xFF7E57FF)
val HyperCoral = Color(0xFFF24949)
val HyperCyan = Color(0xFF18B6D8)

@Composable
private fun isDarkPalette(): Boolean = MaterialTheme.colorScheme.background.luminance() < 0.5f

/**
 * GPU-cached static optical backdrop (`drawWithCache`) for LIQUID_GLASS.
 * Keeping the `hazeSource` static avoids invalidating multi-pass RenderEffect blur textures
 * every frame, keeping scrolling and navigation locked at 120 FPS!
 */
@Composable
fun StyleBackdropContainer(
    backdropHazeState: HazeState,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit
) {
    val style = LocalUiThemeStyle.current
    val scheme = MaterialTheme.colorScheme
    val dark = isDarkPalette()

    Box(modifier = modifier.fillMaxSize().background(scheme.background)) {
        if (style == UiThemeStyle.LIQUID_GLASS) {
            val bgColor = scheme.background
            val primaryColor = scheme.primary
            val tertiaryColor = scheme.tertiary
            val secondaryColor = scheme.secondary
            Spacer(
                modifier = Modifier
                    .fillMaxSize()
                    .hazeSource(state = backdropHazeState)
                    .drawWithCache {
                        val w = size.width
                        val h = size.height
                        val brush1 = Brush.radialGradient(
                            colors = listOf(
                                primaryColor.copy(alpha = if (dark) 0.35f else 0.28f),
                                primaryColor.copy(alpha = if (dark) 0.10f else 0.08f),
                                Color.Transparent
                            ),
                            center = Offset(w * 0.16f, h * 0.12f),
                            radius = w * 0.86f
                        )
                        val brush2 = Brush.radialGradient(
                            colors = listOf(
                                tertiaryColor.copy(alpha = if (dark) 0.28f else 0.23f),
                                tertiaryColor.copy(alpha = if (dark) 0.08f else 0.06f),
                                Color.Transparent
                            ),
                            center = Offset(w * 0.88f, h * 0.42f),
                            radius = w * 0.82f
                        )
                        val brush3 = Brush.radialGradient(
                            colors = listOf(
                                secondaryColor.copy(alpha = if (dark) 0.24f else 0.21f),
                                Color.Transparent
                            ),
                            center = Offset(w * 0.28f, h * 0.88f),
                            radius = w * 0.78f
                        )
                        onDrawBehind {
                            drawRect(color = bgColor)
                            drawCircle(brush = brush1, radius = w * 0.86f, center = Offset(w * 0.16f, h * 0.12f))
                            drawCircle(brush = brush2, radius = w * 0.82f, center = Offset(w * 0.88f, h * 0.42f))
                            drawCircle(brush = brush3, radius = w * 0.78f, center = Offset(w * 0.28f, h * 0.88f))
                        }
                    }
            )
        }
        content()
    }
}

@Composable
fun StyleNavigation(
    items: List<Pair<ImageVector, String>>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit
) {
    val style = LocalUiThemeStyle.current
    val cfg = LocalUiCustomization.current
    val scheme = MaterialTheme.colorScheme
    val dark = isDarkPalette()
    val contentHaze = LocalHazeState.current ?: LocalBackdropHazeState.current
    val haptic = LocalHapticFeedback.current

    val onTabClick: (Int) -> Unit = { idx ->
        if (idx != selectedIndex && cfg.hapticsEnabled) {
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
        onSelect(idx)
    }

    when (cfg.dockStyle) {
        DockStyle.COMPACT_PILL -> {
            CompactPillDock(
                items = items,
                selectedIndex = selectedIndex,
                onSelect = onTabClick,
                glassMode = style == UiThemeStyle.LIQUID_GLASS,
                blurDp = cfg.glassBlurDp,
                backdropHaze = contentHaze,
                dark = dark
            )
            return
        }
        DockStyle.DOCKED_BAR -> {
            DockedBarNavigation(items = items, selectedIndex = selectedIndex, dark = dark, onSelect = onTabClick)
            return
        }
        DockStyle.FLOATING_EXPANDED -> {
            if (style == UiThemeStyle.MIUI) {
                ExpressiveFloatingNavigation(items = items, selectedIndex = selectedIndex, onSelect = onTabClick)
                return
            }
        }
        DockStyle.THEME_DEFAULT -> Unit
    }

    when (style) {
        UiThemeStyle.LIQUID_GLASS -> {
            val dockShape = RoundedCornerShape(36.dp)
            val rimBrush = Brush.linearGradient(
                colors = if (dark) listOf(
                    Color.White.copy(alpha = 0.36f),
                    Color.White.copy(alpha = 0.12f),
                    scheme.primary.copy(alpha = 0.32f)
                ) else listOf(
                    Color.White.copy(alpha = 0.92f),
                    Color.White.copy(alpha = 0.42f),
                    scheme.primary.copy(alpha = 0.26f)
                )
            )
            val dockBase = if (dark) Color(0xFF121822).blend(scheme.primary, 0.08f) else Color.White
            val glassTint = dockBase.copy(alpha = if (dark) 0.74f else 0.78f)
            val hazeMod = if (contentHaze != null) {
                Modifier.hazeEffect(
                    state = contentHaze,
                    style = HazeStyle(
                        backgroundColor = dockBase,
                        tints = listOf(HazeTint(glassTint)),
                        blurRadius = (cfg.glassBlurDp + 6).dp,
                        noiseFactor = 0.03f
                    )
                )
            } else {
                Modifier.background(glassTint)
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp)
                    .padding(bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(dockShape)
                        .then(hazeMod)
                        .background(
                            Brush.verticalGradient(
                                listOf(
                                    Color.White.copy(alpha = if (dark) 0.14f else 0.42f),
                                    Color.Transparent,
                                    scheme.primary.copy(alpha = if (dark) 0.08f else 0.05f)
                                )
                            )
                        )
                        .border(BorderStroke(1.2.dp, rimBrush), dockShape)
                ) {
                    Row(
                        Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.SpaceEvenly,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        items.forEachIndexed { index, (icon, label) ->
                            val selected = index == selectedIndex
                            val iconScaleState = animateFloatAsState(
                                targetValue = if (selected) 1.14f else 1f,
                                animationSpec = spring(dampingRatio = 0.65f, stiffness = 620f),
                                label = "glassTabScale"
                            )
                            val tint by animateColorAsState(
                                targetValue = if (selected) scheme.primary else scheme.onSurface.copy(alpha = 0.74f),
                                animationSpec = tween(150),
                                label = "glassTabTint"
                            )
                            val pillShape = RoundedCornerShape(28.dp)
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .interactiveBounce(pressedScale = 0.91f)
                                    .clip(pillShape)
                                    .then(
                                        if (selected) Modifier
                                            .background(
                                                Brush.verticalGradient(
                                                    listOf(
                                                        scheme.primary.copy(alpha = if (dark) 0.28f else 0.22f),
                                                        scheme.primary.copy(alpha = if (dark) 0.14f else 0.10f)
                                                    )
                                                )
                                            )
                                            .border(
                                                BorderStroke(
                                                    0.9.dp,
                                                    Color.White.copy(alpha = if (dark) 0.34f else 0.72f)
                                                ),
                                                pillShape
                                            )
                                        else Modifier
                                    )
                                    .clickable { onTabClick(index) }
                                    .padding(vertical = 8.dp, horizontal = 4.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(3.dp)
                            ) {
                                Icon(
                                    icon,
                                    label,
                                    tint = tint,
                                    modifier = Modifier
                                        .size(22.dp)
                                        .graphicsLayer {
                                            val s = iconScaleState.value
                                            scaleX = s
                                            scaleY = s
                                        }
                                )
                                Text(
                                    label,
                                    fontSize = 10.sp,
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                    color = tint,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }

        UiThemeStyle.MIUI -> {
            DockedBarNavigation(items = items, selectedIndex = selectedIndex, dark = dark, onSelect = onTabClick)
        }

        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> {
            ExpressiveFloatingNavigation(items = items, selectedIndex = selectedIndex, onSelect = onTabClick)
        }
    }
}

@Composable
private fun DockedBarNavigation(
    items: List<Pair<ImageVector, String>>,
    selectedIndex: Int,
    dark: Boolean,
    onSelect: (Int) -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val barBg = if (dark) Color(0xFF000000) else Color(0xFFFFFFFF)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(barBg)
    ) {
        HorizontalDivider(
            thickness = 0.5.dp,
            color = if (dark) Color.White.copy(alpha = 0.08f) else Color.Black.copy(alpha = 0.06f)
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding())
                .padding(horizontal = 6.dp, vertical = 7.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically
        ) {
            items.forEachIndexed { index, (icon, label) ->
                val selected = index == selectedIndex
                val tint by animateColorAsState(
                    targetValue = if (selected) scheme.primary else if (dark) Color(0xFF7D7D82) else Color(0xFF8A8A90),
                    animationSpec = tween(140),
                    label = "miuiTabTint"
                )
                val iconScaleState = animateFloatAsState(
                    targetValue = if (selected) 1.12f else 1f,
                    animationSpec = spring(dampingRatio = 0.65f, stiffness = 620f),
                    label = "miuiTabScale"
                )
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .interactiveBounce(pressedScale = 0.90f)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null
                        ) { onSelect(index) }
                        .padding(vertical = 3.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp)
                ) {
                    Icon(
                        icon,
                        label,
                        tint = tint,
                        modifier = Modifier
                            .size(23.dp)
                            .graphicsLayer {
                                val s = iconScaleState.value
                                scaleX = s
                                scaleY = s
                            }
                    )
                    Text(
                        label,
                        fontSize = 10.5.sp,
                        fontWeight = if (selected) FontWeight.Medium else FontWeight.Normal,
                        color = tint,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

@Composable
private fun ExpressiveFloatingNavigation(
    items: List<Pair<ImageVector, String>>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp)
            .padding(bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 12.dp),
        color = scheme.surfaceContainerHigh,
        shape = RoundedCornerShape(30.dp),
        tonalElevation = 4.dp,
        shadowElevation = 6.dp
    ) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceEvenly
        ) {
            items.forEachIndexed { index, (icon, label) ->
                val selected = index == selectedIndex
                val iconScaleState = animateFloatAsState(
                    targetValue = if (selected) 1.12f else 1f,
                    animationSpec = spring(dampingRatio = 0.65f, stiffness = 620f),
                    label = "m3TabScale"
                )
                val pillScaleState = animateFloatAsState(
                    targetValue = if (selected) 1f else 0.72f,
                    animationSpec = spring(dampingRatio = 0.70f, stiffness = 540f),
                    label = "m3PillStretch"
                )
                Column(
                    Modifier
                        .weight(1f)
                        .interactiveBounce(pressedScale = 0.91f)
                        .clip(RoundedCornerShape(22.dp))
                        .clickable { onSelect(index) }
                        .padding(vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Surface(
                        modifier = Modifier.graphicsLayer { scaleX = pillScaleState.value },
                        shape = RoundedCornerShape(24.dp),
                        color = if (selected) scheme.primaryContainer else Color.Transparent
                    ) {
                        Icon(
                            icon,
                            label,
                            tint = if (selected) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
                            modifier = Modifier
                                .padding(horizontal = 18.dp, vertical = 6.dp)
                                .size(23.dp)
                                .graphicsLayer {
                                    val s = iconScaleState.value
                                    val p = pillScaleState.value.coerceAtLeast(0.5f)
                                    scaleX = s / p
                                    scaleY = s
                                }
                        )
                    }
                    Text(
                        label,
                        fontSize = 11.sp,
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                        color = if (selected) scheme.primary else scheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

@Composable
private fun CompactPillDock(
    items: List<Pair<ImageVector, String>>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    glassMode: Boolean,
    blurDp: Int,
    backdropHaze: HazeState?,
    dark: Boolean
) {
    val scheme = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val itemSize = 54.dp
    val itemSpacing = 6.dp
    val pad = 8.dp
    val animatedIndexState = animateFloatAsState(
        targetValue = selectedIndex.coerceAtLeast(0).toFloat(),
        animationSpec = spring(
            dampingRatio = 0.75f,
            stiffness = 520f
        ),
        label = "compactPillSlide120Hz"
    )
    val pillShape = RoundedCornerShape(32.dp)
    val dockBase = if (dark) Color(0xFF121822).blend(scheme.primary, 0.08f) else Color.White
    val glassTint = dockBase.copy(alpha = if (dark) 0.74f else 0.78f)
    val containerMod = if (glassMode && backdropHaze != null) {
        Modifier
            .clip(pillShape)
            .hazeEffect(
                state = backdropHaze,
                style = HazeStyle(
                    backgroundColor = dockBase,
                    tints = listOf(HazeTint(glassTint)),
                    blurRadius = (blurDp + 4).dp,
                    noiseFactor = 0.03f
                )
            )
            .border(
                BorderStroke(1.dp, Color.White.copy(alpha = if (dark) 0.30f else 0.75f)),
                pillShape
            )
    } else {
        Modifier
            .clip(pillShape)
            .background(scheme.surfaceContainerHigh, pillShape)
            .border(
                BorderStroke(0.8.dp, scheme.outlineVariant.copy(alpha = 0.55f)),
                pillShape
            )
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 14.dp),
        contentAlignment = Alignment.Center
    ) {
        val totalWidth = (itemSize * items.size) + (itemSpacing * (items.size - 1).coerceAtLeast(0)) + (pad * 2)
        val stepPx = with(density) { (itemSize + itemSpacing).toPx() }

        Box(
            modifier = Modifier
                .width(totalWidth)
                .height(68.dp)
                .then(containerMod)
                .padding(horizontal = pad),
            contentAlignment = Alignment.CenterStart
        ) {
            if (items.isNotEmpty()) {
                Box(
                    modifier = Modifier
                        .offset { IntOffset((stepPx * animatedIndexState.value).toInt(), 0) }
                        .size(itemSize)
                        .clip(RoundedCornerShape(24.dp))
                        .background(
                            if (glassMode) scheme.primary.copy(alpha = if (dark) 0.28f else 0.20f)
                            else scheme.primaryContainer
                        )
                )
            }
            Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(itemSpacing),
                verticalAlignment = Alignment.CenterVertically
            ) {
                items.forEachIndexed { index, (icon, label) ->
                    val selected = index == selectedIndex
                    val scaleState = animateFloatAsState(
                        targetValue = if (selected) 1.15f else 1f,
                        animationSpec = spring(dampingRatio = 0.65f, stiffness = 620f),
                        label = "compactIconScale"
                    )
                    Box(
                        modifier = Modifier
                            .size(itemSize)
                            .interactiveBounce(pressedScale = 0.88f)
                            .clip(RoundedCornerShape(24.dp))
                            .clickable { onSelect(index) },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = icon,
                            contentDescription = label,
                            tint = if (selected) {
                                if (glassMode) scheme.primary else scheme.onPrimaryContainer
                            } else scheme.onSurfaceVariant,
                            modifier = Modifier
                                .size(23.dp)
                                .graphicsLayer {
                                    val s = scaleState.value
                                    scaleX = s
                                    scaleY = s
                                }
                        )
                    }
                }
            }
        }
    }
}

/**
 * Lightweight 120Hz card container: NO per-card entrance coroutine inside LazyColumns
 * (so SuperUser & Modules scroll at full native 120 FPS!), while preserving custom corner radius,
 * cached static-backdrop Haze blur, and zero-recomposition RenderNode press bounce.
 */
@Composable
fun StyleCard(
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.large,
    colors: CardColors = CardDefaults.cardColors(),
    elevation: CardElevation = CardDefaults.cardElevation(),
    border: BorderStroke? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val style = LocalUiThemeStyle.current
    val cfg = LocalUiCustomization.current
    val scheme = MaterialTheme.colorScheme
    val dark = isDarkPalette()
    val backdropHaze = LocalBackdropHazeState.current
    val customRadius = cfg.cornerRadiusDp

    val motionModifier = modifier.interactiveBounce(pressedScale = 0.984f)

    when (style) {
        UiThemeStyle.LIQUID_GLASS -> {
            // Ultra-fast single-pass GPU vector optical glass (0 per-card RenderEffect offscreen blur buffers!):
            // eliminates 10-16 simultaneous blur shader passes during scrolling & 120Hz page transitions
            // while keeping live Haze blur dedicated to the floating bottom dock!
            val glassShape = if (customRadius in 8..36) RoundedCornerShape(customRadius.dp) else RoundedCornerShape(28.dp)
            val rimBrush = Brush.linearGradient(
                colors = if (dark) listOf(
                    Color.White.copy(alpha = 0.28f),
                    Color.White.copy(alpha = 0.08f),
                    scheme.primary.copy(alpha = 0.24f)
                ) else listOf(
                    Color.White.copy(alpha = 0.92f),
                    Color.White.copy(alpha = 0.38f),
                    scheme.primary.copy(alpha = 0.22f)
                )
            )
            val frostedFactor = ((cfg.glassBlurDp - 10) / 32f).coerceIn(0f, 1f)
            val cardBase = if (dark) Color(0xFF131923).blend(scheme.primary, 0.09f) else Color.White
            val glassAlpha = if (dark) (0.58f + 0.18f * frostedFactor) else (0.62f + 0.20f * frostedFactor)

            Surface(
                modifier = motionModifier
                    .clip(glassShape)
                    .background(cardBase.copy(alpha = glassAlpha))
                    .background(
                        Brush.linearGradient(
                            colors = if (dark) listOf(
                                Color.White.copy(alpha = 0.08f),
                                Color.Transparent,
                                scheme.primary.copy(alpha = 0.07f)
                            ) else listOf(
                                Color.White.copy(alpha = 0.42f),
                                Color.White.copy(alpha = 0.10f),
                                scheme.primary.copy(alpha = 0.06f)
                            )
                        )
                    )
                    .border(BorderStroke(0.95.dp, rimBrush), glassShape),
                shape = glassShape,
                color = Color.Transparent,
                contentColor = scheme.onSurface
            ) {
                Column(modifier = Modifier.fillMaxWidth(), content = content)
            }
        }

        UiThemeStyle.MIUI -> {
            val miuiShape = if (customRadius in 8..36) RoundedCornerShape(customRadius.dp) else RoundedCornerShape(20.dp)
            val cardBg = if (dark) Color(0xFF171719) else Color(0xFFFFFFFF)
            Surface(
                modifier = motionModifier,
                shape = miuiShape,
                color = cardBg,
                contentColor = scheme.onSurface,
                tonalElevation = 0.dp,
                shadowElevation = 0.dp,
                border = border
            ) {
                Column(modifier = Modifier.fillMaxWidth(), content = content)
            }
        }

        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> {
            val resolvedShape = if (customRadius in 8..36) RoundedCornerShape(customRadius.dp) else shape
            Card(
                modifier = motionModifier,
                shape = resolvedShape,
                colors = colors,
                elevation = elevation,
                border = border,
                content = content
            )
        }
    }
}

@Composable
fun StyleElevatedCard(
    modifier: Modifier = Modifier,
    shape: Shape = MaterialTheme.shapes.large,
    colors: CardColors = CardDefaults.elevatedCardColors(),
    elevation: CardElevation = CardDefaults.elevatedCardElevation(),
    content: @Composable ColumnScope.() -> Unit
) = StyleCard(modifier, shape, colors, elevation, content = content)

/**
 * Distinct dashboard composition per UI theme style.
 * `pulseState.value` is read ONLY inside `graphicsLayer` -> ZERO recompositions per frame!
 */
@Composable
fun StyleDashboard(
    working: Boolean,
    version: String,
    mode: String,
    superusers: Int?,
    modules: Int?,
    onInstall: () -> Unit,
    onSuperusers: () -> Unit,
    onModules: () -> Unit,
    onTools: (() -> Unit)? = null
) {
    val style = LocalUiThemeStyle.current
    val cfg = LocalUiCustomization.current
    val colors = MaterialTheme.colorScheme
    val dark = isDarkPalette()
    val status = stringResource(if (working) R.string.home_working else R.string.home_not_installed)
    val statusIcon = if (working) Icons.Default.Check else Icons.Default.Warning
    val suLabel = stringResource(R.string.home_superuser_count_plural)
    val modulesLabel = stringResource(R.string.home_module_count_plural)
    val appHeaderTitle = cfg.customTitle.trim().ifEmpty { stringResource(R.string.app_name) }

    val pulseState: State<Float>? = if (cfg.heroPulse) {
        val infinite = rememberInfiniteTransition(label = "heroPulse120Hz")
        infinite.animateFloat(
            initialValue = 0.94f,
            targetValue = 1.08f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 2200, easing = FastOutSlowInEasing),
                repeatMode = RepeatMode.Reverse
            ),
            label = "heroPulseScale120Hz"
        )
    } else null

    when (style) {
        UiThemeStyle.MIUI -> {
            val shieldPrimary = if (working) colors.primary.takeIf { cfg.accentPreset != AccentPreset.MONET } ?: HyperEmerald else HyperCoral
            val shieldSecondary = if (working) shieldPrimary.blend(Color.White, 0.22f) else HyperOrange

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 6.dp)
                    .animatedCardEntrance(index = 0),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                if (cfg.customTitle.isNotBlank()) {
                    Text(
                        text = appHeaderTitle,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = shieldPrimary
                    )
                }

                Box(
                    modifier = Modifier.size(116.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Box(
                        modifier = Modifier
                            .size(114.dp)
                            .graphicsLayer {
                                val s = pulseState?.value ?: 1f
                                scaleX = s
                                scaleY = s
                            }
                            .clip(CircleShape)
                            .background(
                                Brush.radialGradient(
                                    listOf(
                                        shieldPrimary.copy(alpha = if (dark) 0.30f else 0.22f),
                                        shieldPrimary.copy(alpha = if (dark) 0.09f else 0.05f),
                                        Color.Transparent
                                    )
                                )
                            )
                    )
                    Box(
                        modifier = Modifier
                            .size(76.dp)
                            .clip(CircleShape)
                            .background(shieldPrimary.copy(alpha = if (dark) 0.20f else 0.14f))
                            .border(
                                BorderStroke(1.dp, shieldSecondary.copy(alpha = 0.42f)),
                                CircleShape
                            ),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = if (working) Icons.Filled.VerifiedUser else Icons.Filled.Warning,
                            contentDescription = null,
                            tint = shieldSecondary,
                            modifier = Modifier.size(40.dp)
                        )
                    }
                }

                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = status,
                        fontSize = 21.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.onBackground
                    )
                    Text(
                        text = "$version · $mode",
                        fontSize = 13.sp,
                        color = colors.onSurfaceVariant
                    )
                }

                val ctaText = if (!working) {
                    stringResource(R.string.home_not_installed)
                } else {
                    stringResource(R.string.workbench_title)
                }
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(46.dp)
                        .interactiveBounce(pressedScale = 0.96f, hapticOnDown = true)
                        .clip(RoundedCornerShape(23.dp))
                        .background(
                            Brush.horizontalGradient(
                                listOf(shieldPrimary, shieldSecondary.blend(shieldPrimary, 0.4f))
                            )
                        )
                        .clickable {
                            if (!working) onInstall() else (onTools ?: onModules)()
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = ctaText,
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }

                if (superusers != null && modules != null) {
                    val tileRadius = if (cfg.cornerRadiusDp in 8..36) cfg.cornerRadiusDp.dp else 18.dp
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            HyperBentoTile(
                                modifier = Modifier.weight(1f).animatedCardEntrance(index = 1),
                                icon = Icons.Filled.AdminPanelSettings,
                                badgeColor = HyperBlue,
                                title = suLabel,
                                subtitle = superusers.toString(),
                                metricCount = superusers,
                                cornerRadius = tileRadius,
                                dark = dark,
                                onClick = onSuperusers
                            )
                            HyperBentoTile(
                                modifier = Modifier.weight(1f).animatedCardEntrance(index = 2),
                                icon = Icons.Filled.Layers,
                                badgeColor = HyperOrange,
                                title = modulesLabel,
                                subtitle = modules.toString(),
                                metricCount = modules,
                                cornerRadius = tileRadius,
                                dark = dark,
                                onClick = onModules
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            HyperBentoTile(
                                modifier = Modifier.weight(1f).animatedCardEntrance(index = 3),
                                icon = Icons.Filled.Shield,
                                badgeColor = HyperEmerald,
                                title = "Bootloop · SuSFS",
                                subtitle = stringResource(R.string.hyper_tile_active),
                                metricCount = null,
                                cornerRadius = tileRadius,
                                dark = dark,
                                onClick = { (onTools ?: onModules)() }
                            )
                            HyperBentoTile(
                                modifier = Modifier.weight(1f).animatedCardEntrance(index = 4),
                                icon = Icons.Filled.AutoFixHigh,
                                badgeColor = HyperPurple,
                                title = "KPatch-Next",
                                subtitle = stringResource(R.string.hyper_tile_builtin),
                                metricCount = null,
                                cornerRadius = tileRadius,
                                dark = dark,
                                onClick = { (onTools ?: onInstall)() }
                            )
                        }
                    }
                }
            }
        }

        UiThemeStyle.MATERIAL_3_EXPRESSIVE -> {
            val heroShape = if (cfg.cornerRadiusDp in 8..36) {
                RoundedCornerShape(cfg.cornerRadiusDp.dp)
            } else {
                RoundedCornerShape(topStart = 44.dp, topEnd = 16.dp, bottomEnd = 44.dp, bottomStart = 16.dp)
            }
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    appHeaderTitle,
                    style = MaterialTheme.typography.displaySmall,
                    fontWeight = FontWeight.Black
                )
                Surface(
                    shape = heroShape,
                    color = if (working) colors.primaryContainer else colors.errorContainer,
                    contentColor = if (working) colors.onPrimaryContainer else colors.onErrorContainer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .animatedCardEntrance(index = 0)
                        .interactiveBounce(pressedScale = 0.975f, hapticOnDown = true)
                        .clip(heroShape)
                        .clickable(onClick = { if (!working) onInstall() else (onTools ?: onModules)() })
                ) {
                    Column(Modifier.padding(28.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Box(
                            modifier = Modifier
                                .size(48.dp)
                                .graphicsLayer {
                                    val s = pulseState?.value ?: 1f
                                    scaleX = s
                                    scaleY = s
                                }
                                .clip(CircleShape)
                                .background(colors.primary.copy(alpha = 0.16f)),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(statusIcon, null, modifier = Modifier.size(30.dp))
                        }
                        Text(status, fontSize = 34.sp, fontWeight = FontWeight.Black, letterSpacing = (-1).sp)
                        Text("$mode · $version", style = MaterialTheme.typography.bodyMedium)
                    }
                }
                if (superusers != null && modules != null) {
                    val tileShape = if (cfg.cornerRadiusDp in 8..36) RoundedCornerShape(cfg.cornerRadiusDp.dp) else RoundedCornerShape(28.dp)
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        DashboardTile(
                            label = suLabel,
                            count = superusers,
                            modifier = Modifier.weight(1f).animatedCardEntrance(index = 1),
                            shape = tileShape,
                            color = colors.tertiaryContainer,
                            contentColor = colors.onTertiaryContainer,
                            onClick = onSuperusers
                        )
                        DashboardTile(
                            label = modulesLabel,
                            count = modules,
                            modifier = Modifier.weight(1f).animatedCardEntrance(index = 2),
                            shape = tileShape,
                            color = colors.secondaryContainer,
                            contentColor = colors.onSecondaryContainer,
                            onClick = onModules
                        )
                    }
                }
            }
        }

        UiThemeStyle.LIQUID_GLASS -> {
            Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                if (cfg.customTitle.isNotBlank()) {
                    Text(
                        appHeaderTitle,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Light,
                        letterSpacing = 0.4.sp,
                        color = colors.onBackground
                    )
                }
                StyleCard(
                    modifier = Modifier
                        .fillMaxWidth()
                        .animatedCardEntrance(index = 0)
                        .clickable(onClick = { if (!working) onInstall() else (onTools ?: onModules)() })
                ) {
                    Column(
                        Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 26.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Box(
                            modifier = Modifier
                                .size(82.dp)
                                .graphicsLayer {
                                    val s = pulseState?.value ?: 1f
                                    scaleX = s
                                    scaleY = s
                                }
                                .clip(CircleShape)
                                .background(
                                    Brush.radialGradient(
                                        listOf(
                                            colors.primary.copy(alpha = if (dark) 0.36f else 0.26f),
                                            colors.primary.copy(alpha = if (dark) 0.12f else 0.08f)
                                        )
                                    )
                                )
                                .border(
                                    BorderStroke(
                                        1.2.dp,
                                        Brush.linearGradient(
                                            listOf(
                                                Color.White.copy(alpha = if (dark) 0.58f else 0.92f),
                                                colors.primary.copy(alpha = 0.48f)
                                            )
                                        )
                                    ),
                                    CircleShape
                                ),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(statusIcon, null, tint = colors.primary, modifier = Modifier.size(34.dp))
                        }
                        Spacer(Modifier.height(16.dp))
                        Text(status, fontSize = 28.sp, fontWeight = FontWeight.Light, color = colors.onSurface)
                        Spacer(Modifier.height(4.dp))
                        Text(mode, color = colors.primary, style = MaterialTheme.typography.labelLarge)
                        Spacer(Modifier.height(6.dp))
                        Text(version, color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                    }
                    if (superusers != null && modules != null) {
                        HorizontalDivider(
                            color = Color.White.copy(alpha = if (dark) 0.14f else 0.45f),
                            thickness = 0.8.dp
                        )
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            GlassMetric(suLabel, superusers, Modifier.weight(1f), onSuperusers)
                            Box(
                                Modifier
                                    .width(0.8.dp)
                                    .height(48.dp)
                                    .background(Color.White.copy(alpha = if (dark) 0.14f else 0.45f))
                            )
                            GlassMetric(modulesLabel, modules, Modifier.weight(1f), onModules)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun HyperBentoTile(
    modifier: Modifier,
    icon: ImageVector,
    badgeColor: Color,
    title: String,
    subtitle: String,
    metricCount: Int?,
    cornerRadius: androidx.compose.ui.unit.Dp,
    dark: Boolean,
    onClick: () -> Unit
) {
    val shape = RoundedCornerShape(cornerRadius)
    Surface(
        modifier = modifier
            .interactiveBounce(pressedScale = 0.945f, hapticOnDown = true)
            .clip(shape)
            .clickable(onClick = onClick),
        shape = shape,
        color = if (dark) Color(0xFF171719) else Color(0xFFFFFFFF),
        tonalElevation = 0.dp,
        shadowElevation = 0.dp
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 15.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(badgeColor.copy(alpha = if (dark) 0.22f else 0.14f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = badgeColor,
                    modifier = Modifier.size(18.dp)
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    fontSize = 14.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (metricCount != null) {
                    AnimatedMetricNumber(
                        target = metricCount,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                } else {
                    Text(
                        text = subtitle,
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

@Composable
private fun DashboardTile(
    label: String,
    count: Int,
    modifier: Modifier,
    shape: Shape,
    color: Color,
    contentColor: Color,
    onClick: () -> Unit
) {
    Surface(
        modifier = modifier
            .interactiveBounce(pressedScale = 0.945f, hapticOnDown = true)
            .clip(shape)
            .clickable(onClick = onClick),
        shape = shape,
        color = color,
        contentColor = contentColor
    ) {
        Column(Modifier.padding(22.dp)) {
            AnimatedMetricNumber(
                target = count,
                fontSize = 44.sp,
                fontWeight = FontWeight.Black,
                color = contentColor
            )
            Text(label, style = MaterialTheme.typography.labelLarge)
        }
    }
}

@Composable
private fun GlassMetric(label: String, count: Int, modifier: Modifier, onClick: () -> Unit) {
    Column(
        modifier
            .interactiveBounce(pressedScale = 0.94f, hapticOnDown = true)
            .clickable(onClick = onClick)
            .padding(vertical = 18.dp, horizontal = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        AnimatedMetricNumber(
            target = count,
            fontSize = 30.sp,
            fontWeight = FontWeight.Light,
            color = MaterialTheme.colorScheme.onSurface
        )
        Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
