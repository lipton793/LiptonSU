package com.rifsxd.ksunext.ui.screen

import android.content.Context
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Animation
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Contrast
import androidx.compose.material.icons.filled.DarkMode
import androidx.compose.material.icons.filled.Dock
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.RoundedCorner
import androidx.compose.material.icons.filled.Speed
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material.icons.filled.Translate
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.filled.Vibration
import androidx.compose.material.icons.filled.ViewCarousel
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.edit
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.dropUnlessResumed
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import com.rifsxd.ksunext.Natives
import com.rifsxd.ksunext.R
import com.rifsxd.ksunext.ui.LocalNavBarEnabled
import com.rifsxd.ksunext.ui.LocalScrollState
import com.rifsxd.ksunext.ui.MainActivity
import com.rifsxd.ksunext.ui.component.SwitchItem
import com.rifsxd.ksunext.ui.rememberScrollConnection
import com.rifsxd.ksunext.ui.theme.*
import com.rifsxd.ksunext.ui.util.LocalSnackbarHost
import com.rifsxd.ksunext.ui.util.LocaleHelper
import com.rifsxd.ksunext.ui.util.refreshActivity
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Destination<RootGraph>
@Composable
fun CustomizationScreen(navigator: DestinationsNavigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val bottomBarScrollState = LocalScrollState.current
    val bottomBarScrollConnection = if (bottomBarScrollState != null) {
        rememberScrollConnection(
            isScrollingDown = bottomBarScrollState.isScrollingDown,
            scrollOffset = bottomBarScrollState.scrollOffset,
            previousScrollOffset = bottomBarScrollState.previousScrollOffset,
            threshold = 30f
        )
    } else null
    val snackBarHost = LocalSnackbarHost.current

    val isManager = Natives.isManager
    val ksuVersion = if (isManager) Natives.version else null

    val scrollState = LocalScrollState.current
    val navBarEnabled = LocalNavBarEnabled.current
    val isNavBarHidden = (scrollState?.isScrollingDown?.value ?: false) || (navBarEnabled?.value == false)
    val navBarPadding = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + if (isNavBarHidden) 0.dp else 112.dp

    val context = LocalContext.current
    val activity = context as? MainActivity
    val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    val cfg = LocalUiCustomization.current
    val updateCfg = LocalUpdateUiCustomization.current
    val currentStyle = LocalUiThemeStyle.current

    var currentAppLocale by remember {
        mutableStateOf(LocaleHelper.getCurrentAppLocale(context))
    }
    var showLanguageSheet by remember { mutableStateOf(false) }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        currentAppLocale = LocaleHelper.getCurrentAppLocale(context)
    }

    val languageOptions = remember(context) {
        listOf(
            LocaleHelper.SYSTEM_LANGUAGE_TAG to context.getString(R.string.system_default)
        ) + LocaleHelper.getSupportedLocales(context)
            .map { it.toLanguageTag() to it.getDisplayName(it) }
            .sortedBy { (_, displayName) -> displayName }
    }
    val currentLanguageTag = currentAppLocale?.toLanguageTag() ?: LocaleHelper.SYSTEM_LANGUAGE_TAG

    val systemDark = isSystemInDarkTheme()
    val effectiveDark = when (cfg.themeMode) {
        ThemeDarkMode.SYSTEM -> systemDark
        ThemeDarkMode.DARK -> true
        ThemeDarkMode.LIGHT -> false
    }

    Scaffold(
        containerColor = if (currentStyle == UiThemeStyle.LIQUID_GLASS) Color.Transparent else MaterialTheme.colorScheme.background,
        topBar = {
            TopBar(
                onBack = dropUnlessResumed { navigator.popBackStack() },
                onReplay = {
                    updateCfg { it.copy(replayToken = it.replayToken + 1) }
                },
                scrollBehavior = scrollBehavior
            )
        },
        snackbarHost = { SnackbarHost(snackBarHost, modifier = Modifier.padding(bottom = navBarPadding)) },
        contentWindowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)
    ) { paddingValues ->
        Column(
            modifier = Modifier
                .padding(paddingValues)
                .let { modifier ->
                    if (bottomBarScrollConnection != null) {
                        modifier
                            .nestedScroll(bottomBarScrollConnection)
                            .nestedScroll(scrollBehavior.nestedScrollConnection)
                    } else {
                        modifier.nestedScroll(scrollBehavior.nestedScrollConnection)
                    }
                }
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp)
                .padding(top = 8.dp, bottom = navBarPadding + 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            // 1. Live Interactive Preview Hero Card
            LiveCustomizationPreviewCard(
                cfg = cfg,
                style = currentStyle,
                onTapReplay = { updateCfg { it.copy(replayToken = it.replayToken + 1) } }
            )

            // 2. Theme Style & Color Palette Card
            StyleCard(modifier = Modifier.fillMaxWidth().animatedCardEntrance(index = 1)) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    SectionHeader(icon = Icons.Filled.Palette, title = stringResource(R.string.settings_theme_style))

                    Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf(
                            Triple(UiThemeStyle.MATERIAL_3_EXPRESSIVE, R.string.theme_material3_expressive, R.string.theme_material3_summary),
                            Triple(UiThemeStyle.LIQUID_GLASS, R.string.theme_liquid_glass, R.string.theme_glass_summary),
                            Triple(UiThemeStyle.MIUI, R.string.theme_miui, R.string.theme_miui_summary)
                        ).forEach { (styleOption, titleRes, sumRes) ->
                            val selected = currentStyle == styleOption
                            val bg by animateColorAsState(
                                targetValue = if (selected) MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.55f)
                                else Color.Transparent,
                                label = "themeRowBg"
                            )
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(bg)
                                    .selectable(
                                        selected = selected,
                                        role = Role.RadioButton,
                                        onClick = { activity?.setUiThemeStyle(styleOption) }
                                    )
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                RadioButton(selected = selected, onClick = null)
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        text = stringResource(titleRes),
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                    Text(
                                        text = stringResource(sumRes),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }

                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.45f))

                    // Dark / Light / System Mode
                    SectionHeader(icon = Icons.Filled.DarkMode, title = stringResource(R.string.cust_dark_mode_title))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        listOf(
                            ThemeDarkMode.SYSTEM to stringResource(R.string.system_default),
                            ThemeDarkMode.DARK to stringResource(R.string.cust_mode_dark),
                            ThemeDarkMode.LIGHT to stringResource(R.string.cust_mode_light)
                        ).forEach { (mode, label) ->
                            FilterChip(
                                selected = cfg.themeMode == mode,
                                onClick = { updateCfg { it.copy(themeMode = mode) } },
                                label = { Text(label) }
                            )
                        }
                    }

                    var enableAmoled by rememberSaveable {
                        mutableStateOf(prefs.getBoolean("enable_amoled", false))
                    }
                    if (effectiveDark) {
                        SwitchItem(
                            icon = Icons.Filled.Contrast,
                            title = stringResource(id = R.string.settings_amoled_mode),
                            summary = stringResource(id = R.string.settings_amoled_mode_summary),
                            checked = enableAmoled,
                            colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                        ) { checked ->
                            activity?.setAmoledMode(checked)
                            enableAmoled = checked
                        }
                    }

                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.45f))

                    // Accent Color Swatches
                    Text(
                        text = stringResource(R.string.cust_accent_title),
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        AccentPreset.entries.forEach { preset ->
                            val selected = cfg.accentPreset == preset
                            val scale by animateFloatAsState(
                                targetValue = if (selected) 1.12f else 1f,
                                animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy),
                                label = "swatchScale"
                            )
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                                modifier = Modifier
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { updateCfg { it.copy(accentPreset = preset) } }
                                    .padding(horizontal = 4.dp, vertical = 4.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(40.dp)
                                        .graphicsLayer {
                                            scaleX = scale
                                            scaleY = scale
                                        }
                                        .clip(CircleShape)
                                        .background(
                                            if (preset == AccentPreset.MONET) {
                                                Brush.sweepGradient(
                                                    listOf(
                                                        Color(0xFF67E8F9),
                                                        Color(0xFF8B5CF6),
                                                        Color(0xFFFF5C8A),
                                                        Color(0xFF25B86F),
                                                        Color(0xFF67E8F9)
                                                    )
                                                )
                                            } else {
                                                Brush.linearGradient(listOf(preset.swatchColor, preset.darkPrimary))
                                            }
                                        )
                                        .border(
                                            BorderStroke(
                                                if (selected) 2.5.dp else 1.dp,
                                                if (selected) MaterialTheme.colorScheme.onSurface
                                                else MaterialTheme.colorScheme.outlineVariant
                                            ),
                                            CircleShape
                                        ),
                                    contentAlignment = Alignment.Center
                                ) {
                                    if (selected) {
                                        Icon(
                                            imageVector = Icons.Filled.Check,
                                            contentDescription = null,
                                            tint = Color.White,
                                            modifier = Modifier.size(18.dp)
                                        )
                                    }
                                }
                                Text(
                                    text = accentLabel(preset),
                                    fontSize = 10.5.sp,
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                    color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                    }

                    // Custom Home Header Title
                    var titleDraft by remember(cfg.customTitle) { mutableStateOf(cfg.customTitle) }
                    OutlinedTextField(
                        value = titleDraft,
                        onValueChange = {
                            val clean = it.take(28)
                            titleDraft = clean
                            updateCfg { old -> old.copy(customTitle = clean) }
                        },
                        singleLine = true,
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(stringResource(R.string.cust_custom_title_label)) },
                        placeholder = { Text(stringResource(R.string.app_name)) }
                    )
                }
            }

            // 3. Animations & Motion Engine Card
            StyleCard(modifier = Modifier.fillMaxWidth().animatedCardEntrance(index = 2)) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        SectionHeader(icon = Icons.Filled.Animation, title = stringResource(R.string.cust_motion_section))
                        FilledTonalButton(
                            onClick = { updateCfg { it.copy(replayToken = it.replayToken + 1) } },
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Icon(Icons.Filled.PlayArrow, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.cust_replay_btn), fontSize = 12.sp)
                        }
                    }

                    // Page Transitions
                    Text(
                        text = stringResource(R.string.cust_page_transition_title),
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.primary
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        listOf(
                            PageTransitionStyle.SPRING_SLIDE to R.string.cust_trans_spring_slide,
                            PageTransitionStyle.SHARED_AXIS_Z to R.string.cust_trans_zoom_depth,
                            PageTransitionStyle.LIQUID_FLOAT to R.string.cust_trans_liquid_float,
                            PageTransitionStyle.CUBE_3D to R.string.cust_trans_cube_3d,
                            PageTransitionStyle.VERTICAL_CASCADE to R.string.cust_trans_vertical,
                            PageTransitionStyle.INSTANT to R.string.cust_trans_instant
                        ).forEach { (item, resId) ->
                            FilterChip(
                                selected = cfg.pageTransition == item,
                                onClick = { updateCfg { it.copy(pageTransition = item) } },
                                label = { Text(stringResource(resId)) }
                            )
                        }
                    }

                    // Card Entrance Animations
                    Text(
                        text = stringResource(R.string.cust_card_entrance_title),
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.primary
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        listOf(
                            CardEntranceStyle.SPRING_CASCADE to R.string.cust_card_spring_cascade,
                            CardEntranceStyle.SCALE_POP to R.string.cust_card_scale_pop,
                            CardEntranceStyle.LATERAL_GLIDE to R.string.cust_card_lateral_glide,
                            CardEntranceStyle.TILT_3D to R.string.cust_card_tilt_3d,
                            CardEntranceStyle.NONE to R.string.cust_anim_off
                        ).forEach { (item, resId) ->
                            FilterChip(
                                selected = cfg.cardEntrance == item,
                                onClick = {
                                    updateCfg { it.copy(cardEntrance = item, replayToken = it.replayToken + 1) }
                                },
                                label = { Text(stringResource(resId)) }
                            )
                        }
                    }

                    // Splash Animation Style
                    Text(
                        text = stringResource(R.string.cust_splash_title),
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.primary
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        listOf(
                            SplashAnimationStyle.PULSE_GLOW to R.string.cust_splash_pulse,
                            SplashAnimationStyle.LIQUID_RIPPLE to R.string.cust_splash_ripple,
                            SplashAnimationStyle.CLASSIC_SPIN to R.string.cust_splash_spin,
                            SplashAnimationStyle.NONE to R.string.cust_anim_off
                        ).forEach { (item, resId) ->
                            FilterChip(
                                selected = cfg.splashStyle == item,
                                onClick = { updateCfg { it.copy(splashStyle = item) } },
                                label = { Text(stringResource(resId)) }
                            )
                        }
                    }

                    // Animation Speed Multiplier
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(Icons.Filled.Speed, contentDescription = null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(18.dp))
                            Text(stringResource(R.string.cust_anim_speed_title), style = MaterialTheme.typography.titleSmall)
                        }
                        Text(
                            text = String.format("%.1fx", cfg.animSpeed),
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    Slider(
                        value = cfg.animSpeed,
                        onValueChange = { v ->
                            val snapped = ((v * 10f).roundToInt() / 10f).coerceIn(0.6f, 1.6f)
                            updateCfg { it.copy(animSpeed = snapped) }
                        },
                        valueRange = 0.6f..1.6f,
                        steps = 9
                    )

                    SwitchItem(
                        icon = Icons.Filled.TouchApp,
                        title = stringResource(R.string.cust_press_bounce_title),
                        summary = stringResource(R.string.cust_press_bounce_summary),
                        checked = cfg.pressBounce,
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                    ) { checked ->
                        updateCfg { it.copy(pressBounce = checked) }
                    }

                    SwitchItem(
                        icon = Icons.Filled.AutoAwesome,
                        title = stringResource(R.string.cust_hero_pulse_title),
                        summary = stringResource(R.string.cust_hero_pulse_summary),
                        checked = cfg.heroPulse,
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                    ) { checked ->
                        updateCfg { it.copy(heroPulse = checked) }
                    }

                    SwitchItem(
                        icon = Icons.Filled.Vibration,
                        title = stringResource(R.string.cust_haptics_title),
                        summary = stringResource(R.string.cust_haptics_summary),
                        checked = cfg.hapticsEnabled,
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                    ) { checked ->
                        updateCfg { it.copy(hapticsEnabled = checked) }
                    }
                }
            }

            // 4. Geometry, Glass Blur & Navigation Dock Card
            StyleCard(modifier = Modifier.fillMaxWidth().animatedCardEntrance(index = 3)) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    SectionHeader(icon = Icons.Filled.RoundedCorner, title = stringResource(R.string.cust_geometry_section))

                    // Corner Radius Slider
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(stringResource(R.string.cust_corner_radius_title), style = MaterialTheme.typography.titleSmall)
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                text = if (cfg.cornerRadiusDp < 8) stringResource(R.string.cust_default_short)
                                else "${cfg.cornerRadiusDp} dp",
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.primary
                            )
                            if (cfg.cornerRadiusDp >= 8) {
                                TextButton(
                                    onClick = { updateCfg { it.copy(cornerRadiusDp = -1) } },
                                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                                ) {
                                    Text(stringResource(R.string.cust_reset_short), fontSize = 12.sp)
                                }
                            }
                        }
                    }
                    Slider(
                        value = (if (cfg.cornerRadiusDp in 8..36) cfg.cornerRadiusDp else 22).toFloat(),
                        onValueChange = { v ->
                            updateCfg { it.copy(cornerRadiusDp = v.roundToInt().coerceIn(8, 36)) }
                        },
                        valueRange = 8f..36f
                    )

                    // Liquid Glass Blur Intensity Slider
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(Icons.Filled.BlurOn, contentDescription = null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(18.dp))
                            Text(stringResource(R.string.cust_glass_blur_title), style = MaterialTheme.typography.titleSmall)
                        }
                        Text(
                            text = "${cfg.glassBlurDp} dp",
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    Slider(
                        value = cfg.glassBlurDp.toFloat(),
                        onValueChange = { v ->
                            updateCfg { it.copy(glassBlurDp = v.roundToInt().coerceIn(10, 42)) }
                        },
                        valueRange = 10f..42f
                    )

                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.45f))

                    // Bottom Dock Style
                    SectionHeader(icon = Icons.Filled.Dock, title = stringResource(R.string.cust_dock_style_title))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        listOf(
                            DockStyle.THEME_DEFAULT to R.string.cust_default_short,
                            DockStyle.COMPACT_PILL to R.string.cust_dock_compact_pill,
                            DockStyle.FLOATING_EXPANDED to R.string.cust_dock_floating,
                            DockStyle.DOCKED_BAR to R.string.cust_dock_bar
                        ).forEach { (item, resId) ->
                            FilterChip(
                                selected = cfg.dockStyle == item,
                                onClick = { updateCfg { it.copy(dockStyle = item) } },
                                label = { Text(stringResource(resId)) }
                            )
                        }
                    }

                    var enableNavBar by rememberSaveable {
                        mutableStateOf(prefs.getBoolean("enable_navbar", true))
                    }
                    SwitchItem(
                        icon = Icons.Filled.Dock,
                        title = stringResource(id = R.string.settings_navbar),
                        summary = stringResource(id = R.string.settings_navbar_summary),
                        checked = enableNavBar,
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                    ) { checked ->
                        activity?.setNavBarEnabled(checked)
                        enableNavBar = checked
                    }

                    var useBanner by rememberSaveable {
                        mutableStateOf(prefs.getBoolean("use_banner", true))
                    }
                    if (ksuVersion != null) {
                        SwitchItem(
                            icon = Icons.Filled.ViewCarousel,
                            title = stringResource(id = R.string.settings_banner),
                            summary = stringResource(id = R.string.settings_banner_summary),
                            checked = useBanner,
                            colors = ListItemDefaults.colors(containerColor = Color.Transparent)
                        ) {
                            prefs.edit { putBoolean("use_banner", it) }
                            useBanner = it
                        }
                    }
                }
            }

            // 5. Language & Reset Card
            StyleCard(modifier = Modifier.fillMaxWidth().animatedCardEntrance(index = 4)) {
                Column(modifier = Modifier.padding(vertical = 6.dp)) {
                    val language = stringResource(id = R.string.settings_language)
                    val currentLanguageDisplay = currentAppLocale?.let { it.getDisplayName(it) }
                        ?: stringResource(R.string.system_default)

                    ListItem(
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                        leadingContent = { Icon(Icons.Filled.Translate, language) },
                        headlineContent = {
                            Text(
                                text = language,
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                        },
                        supportingContent = { Text(currentLanguageDisplay) },
                        modifier = Modifier.clickable { showLanguageSheet = true }
                    )

                    ListItem(
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                        leadingContent = {
                            Icon(
                                Icons.Filled.Refresh,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.error
                            )
                        },
                        headlineContent = {
                            Text(
                                text = stringResource(R.string.cust_reset_all_title),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.error
                            )
                        },
                        supportingContent = { Text(stringResource(R.string.cust_reset_all_summary)) },
                        modifier = Modifier.clickable {
                            updateCfg { UiCustomizationConfig(replayToken = it.replayToken + 1) }
                            activity?.setAmoledMode(false)
                            activity?.setNavBarEnabled(true)
                        }
                    )
                }
            }
        }
    }

    if (showLanguageSheet) {
        LanguageBottomSheet(
            options = languageOptions,
            selectedLanguageTag = currentLanguageTag,
            onDismiss = { showLanguageSheet = false },
            onLanguageSelected = { languageTag ->
                showLanguageSheet = false
                if (languageTag != currentLanguageTag) {
                    LocaleHelper.setAppLocale(context, languageTag)
                    currentAppLocale = LocaleHelper.getCurrentAppLocale(context)
                    if (!LocaleHelper.usesFrameworkLocaleManager) {
                        refreshActivity(context)
                    }
                }
            }
        )
    }
}

@Composable
private fun LiveCustomizationPreviewCard(
    cfg: UiCustomizationConfig,
    style: UiThemeStyle,
    onTapReplay: () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val titleText = cfg.customTitle.trim().ifEmpty { stringResource(R.string.app_name) }

    StyleCard(
        modifier = Modifier
            .fillMaxWidth()
            .animatedCardEntrance(index = 0)
            .clickable { onTapReplay() }
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp, vertical = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(52.dp)
                    .clip(CircleShape)
                    .background(scheme.primary.copy(alpha = 0.18f))
                    .border(BorderStroke(1.dp, scheme.primary.copy(alpha = 0.45f)), CircleShape),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.VerifiedUser,
                    contentDescription = null,
                    tint = scheme.primary,
                    modifier = Modifier.size(26.dp)
                )
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = titleText,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
                Text(
                    text = "${style.name.replace('_', ' ')} · ${String.format("%.1fx", cfg.animSpeed)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.primary
                )
                Text(
                    text = stringResource(R.string.cust_preview_hint),
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.onSurfaceVariant
                )
            }
        }
    }
}

@Composable
private fun SectionHeader(icon: ImageVector, title: String) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(20.dp)
        )
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold
        )
    }
}

@Composable
private fun accentLabel(preset: AccentPreset): String = when (preset) {
    AccentPreset.MONET -> "Monet"
    AccentPreset.GYOKURO_EMERALD -> "Gyokuro"
    AccentPreset.HYPER_BLUE -> "Hyper"
    AccentPreset.SAKURA_CORAL -> "Sakura"
    AccentPreset.ROYAL_VIOLET -> "Violet"
    AccentPreset.CYBER_CYAN -> "Cyan"
    AccentPreset.AMBER_GOLD -> "Amber"
    AccentPreset.CRIMSON_RED -> "Crimson"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LanguageBottomSheet(
    options: List<Pair<String, String>>,
    selectedLanguageTag: String,
    onDismiss: () -> Unit,
    onLanguageSelected: (String) -> Unit
) {
    val sheetState = rememberModalBottomSheetState()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.background
    ) {
        Text(
            text = stringResource(R.string.select_language),
            style = MaterialTheme.typography.titleLarge,
            fontWeight = FontWeight.Black,
            modifier = Modifier
                .padding(horizontal = 24.dp, vertical = 8.dp)
                .semantics { heading() }
        )

        LazyColumn(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f, fill = false)
                .selectableGroup(),
            contentPadding = PaddingValues(bottom = 24.dp)
        ) {
            items(options, key = { (tag, _) -> tag }) { (tag, displayName) ->
                val selected = tag == selectedLanguageTag
                ListItem(
                    headlineContent = { Text(displayName) },
                    trailingContent = { RadioButton(selected = selected, onClick = null) },
                    colors = ListItemDefaults.colors(containerColor = MaterialTheme.colorScheme.background),
                    modifier = Modifier
                        .fillMaxWidth()
                        .selectable(
                            selected = selected,
                            role = Role.RadioButton,
                            onClick = { onLanguageSelected(tag) }
                        )
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TopBar(
    onBack: () -> Unit = {},
    onReplay: () -> Unit = {},
    scrollBehavior: TopAppBarScrollBehavior? = null
) {
    TopAppBar(
        colors = TopAppBarDefaults.topAppBarColors(
            containerColor = if (LocalUiThemeStyle.current == UiThemeStyle.LIQUID_GLASS) Color.Transparent else MaterialTheme.colorScheme.background,
            scrolledContainerColor = if (LocalUiThemeStyle.current == UiThemeStyle.LIQUID_GLASS) Color.Transparent else MaterialTheme.colorScheme.surfaceContainer
        ),
        title = {
            Text(
                text = stringResource(R.string.customization),
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Black,
            )
        },
        navigationIcon = {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null)
            }
        },
        actions = {
            IconButton(onClick = onReplay) {
                Icon(Icons.Filled.AutoAwesome, contentDescription = stringResource(R.string.cust_replay_btn))
            }
        },
        windowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal),
        scrollBehavior = scrollBehavior
    )
}

@Preview
@Composable
private fun CustomizationPreview() {
    CustomizationScreen(EmptyDestinationsNavigator)
}
