package com.rifsxd.ksunext.ui

import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.animation.*
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.ramcosta.composedestinations.DestinationsNavHost
import com.ramcosta.composedestinations.animations.NavHostAnimatedDestinationStyle
import com.ramcosta.composedestinations.generated.NavGraphs
import com.ramcosta.composedestinations.generated.destinations.ExecuteModuleActionScreenDestination
import com.ramcosta.composedestinations.generated.destinations.FlashScreenDestination
import com.ramcosta.composedestinations.generated.destinations.ModuleScreenDestination
import com.ramcosta.composedestinations.generated.destinations.SettingScreenDestination
import com.ramcosta.composedestinations.generated.destinations.SuperUserScreenDestination
import com.ramcosta.composedestinations.utils.isRouteOnBackStackAsState
import com.ramcosta.composedestinations.utils.rememberDestinationsNavigator
import com.rifsxd.ksunext.Natives
import com.rifsxd.ksunext.R
import com.rifsxd.ksunext.ui.screen.BottomBarDestination
import com.rifsxd.ksunext.ui.screen.FlashIt
import com.rifsxd.ksunext.ui.theme.*
import com.rifsxd.ksunext.ui.util.*
import com.rifsxd.ksunext.ui.viewmodel.ModuleViewModel
import com.rifsxd.ksunext.ui.viewmodel.SuperUserViewModel
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.hazeSource
import kotlin.math.abs
import kotlinx.coroutines.launch

data class ScrollState(
    val isScrollingDown: MutableState<Boolean>,
    val scrollOffset: MutableState<Float>,
    val previousScrollOffset: MutableState<Float>,
)

val LocalScrollState = compositionLocalOf<ScrollState?> { null }
val LocalNavBarEnabled = compositionLocalOf<State<Boolean>?> { null }

@Composable
fun rememberScrollConnection(
    isScrollingDown: MutableState<Boolean>,
    scrollOffset: MutableState<Float>,
    previousScrollOffset: MutableState<Float>,
    threshold: Float = 50f
): NestedScrollConnection {
    return remember(isScrollingDown, threshold) {
        object : NestedScrollConnection {
            // Primitive float accumulators avoid Float boxing & Compose Snapshot writes on every 240Hz touch pixel!
            private var currentY = 0f
            private var anchorY = 0f

            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                currentY += available.y
                val scrollDelta = anchorY - currentY
                if (abs(scrollDelta) > threshold) {
                    val down = scrollDelta > 0f
                    if (isScrollingDown.value != down) {
                        isScrollingDown.value = down
                    }
                    anchorY = currentY
                }
                return Offset.Zero
            }

            override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
                anchorY = currentY
                return super.onPostFling(consumed, available)
            }
        }
    }
}

fun Modifier.horizontalSwipeNavigator(
    currentRoute: String?,
    destinations: List<BottomBarDestination>,
    isRtl: Boolean,
    onNavigate: (Int) -> Unit
): Modifier = pointerInput(currentRoute, isRtl) {
    var totalDx = 0f
    var lockedHorizontal = false
    detectHorizontalDragGestures(
        onDragStart = {
            totalDx = 0f
            lockedHorizontal = false
        },
        onHorizontalDrag = { change, dragAmount ->
            totalDx += dragAmount
            if (!lockedHorizontal && abs(totalDx) > 36f) {
                lockedHorizontal = true
            }
            if (lockedHorizontal) {
                change.consume()
            }
        },
        onDragEnd = {
            val threshold = 165f
            if (lockedHorizontal && abs(totalDx) > threshold) {
                val currentIndex = destinations.indexOfFirst { it.direction.route == currentRoute }
                if (currentIndex == -1) return@detectHorizontalDragGestures
                if (if (isRtl) totalDx > 0 else totalDx < 0) {
                    val next = (currentIndex + 1).coerceAtMost(destinations.lastIndex)
                    if (next != currentIndex) onNavigate(next)
                } else {
                    val prev = (currentIndex - 1).coerceAtLeast(0)
                    if (prev != currentIndex) onNavigate(prev)
                }
            }
        }
    )
}

fun Modifier.trackScroll(
    isScrollingDown: MutableState<Boolean>,
    scrollOffset: MutableState<Float>,
    previousScrollOffset: MutableState<Float>,
    threshold: Float = 50f
): Modifier {
    val scrollConnection = object : NestedScrollConnection {
        private var currentY = 0f
        private var anchorY = 0f

        override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
            currentY += available.y
            val scrollDelta = anchorY - currentY
            if (abs(scrollDelta) > threshold) {
                val down = scrollDelta > 0f
                if (isScrollingDown.value != down) {
                    isScrollingDown.value = down
                }
                anchorY = currentY
            }
            return Offset.Zero
        }

        override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
            anchorY = currentY
            return super.onPostFling(consumed, available)
        }
    }
    return this.nestedScroll(scrollConnection)
}

class MainActivity : FragmentActivity() {

    private val appLockState = mutableStateOf(false)
    private var pendingIntent: Intent? = null
    var zipUri by mutableStateOf<ArrayList<Uri>?>(null)

    enum class NavigateLocation { SUPERUSER, MODULES, SETTINGS }

    var navigateLoc by mutableStateOf<NavigateLocation?>(null)
    var moduleActionId by mutableStateOf<String?>(null)
    var amoledModeState = mutableStateOf(false)
    var uiThemeStyleState = mutableStateOf(UiThemeStyle.MATERIAL_3_EXPRESSIVE)
    var navBarEnabled = mutableStateOf(true)
    var uiCustomizationState = mutableStateOf(UiCustomizationConfig())

    val moduleViewModel: ModuleViewModel by viewModels()
    val superUserViewModel: SuperUserViewModel by viewModels()

    override fun attachBaseContext(newBase: Context?) {
        super.attachBaseContext(newBase?.let { LocaleHelper.applyLanguage(it) })
    }

    private var refreshRateVoterSurface: SurfaceView? = null

    /**
     * 3-Layer 120Hz hardware refresh-rate lock for Xiaomi HyperOS / AOSP Android 14-16:
     * 1) WindowManager.LayoutParams preferredDisplayModeId + preferredRefreshRate (re-applied after enableEdgeToEdge).
     * 2) Recursive Android 15/16 ARR `View.setRequestedFrameRate(maxHz)` on DecorView & AndroidComposeView.
     * 3) 1x1 transparent SurfaceView `Surface.setFrameRate(maxHz, ..., CHANGE_FRAME_RATE_ALWAYS)` vote in SurfaceFlinger.
     */
    fun enforceMaxRefreshRate() {
        try {
            val disp = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                display ?: window?.decorView?.display
            } else {
                @Suppress("DEPRECATION")
                windowManager.defaultDisplay
            } ?: return

            val currentMode = disp.mode
            val bestMode = disp.supportedModes
                .filter { it.physicalWidth == currentMode.physicalWidth && it.physicalHeight == currentMode.physicalHeight }
                .maxByOrNull { it.refreshRate }
                ?: disp.supportedModes.maxByOrNull { it.refreshRate }
                ?: return

            val targetHz = bestMode.refreshRate.coerceAtLeast(120f)
            val attrs = window.attributes
            if (attrs.preferredDisplayModeId != bestMode.modeId || attrs.preferredRefreshRate != bestMode.refreshRate) {
                attrs.preferredDisplayModeId = bestMode.modeId
                attrs.preferredRefreshRate = bestMode.refreshRate
                window.attributes = attrs
            }

            if (Build.VERSION.SDK_INT >= 35) {
                fun applyArrVoteRecursively(v: View) {
                    v.requestedFrameRate = targetHz
                    if (v is ViewGroup) {
                        for (i in 0 until v.childCount) {
                            applyArrVoteRecursively(v.getChildAt(i))
                        }
                    }
                }
                window.decorView?.let { applyArrVoteRecursively(it) }
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && refreshRateVoterSurface == null) {
                val contentRoot = findViewById<ViewGroup>(android.R.id.content)
                if (contentRoot != null) {
                    val sv = SurfaceView(this).apply {
                        isClickable = false
                        isFocusable = false
                        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                        alpha = 0.02f
                        holder.setFormat(PixelFormat.TRANSPARENT)
                        holder.addCallback(object : SurfaceHolder.Callback {
                            override fun surfaceCreated(h: SurfaceHolder) {
                                try {
                                    h.surface.setFrameRate(
                                        targetHz,
                                        Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,
                                        Surface.CHANGE_FRAME_RATE_ALWAYS
                                    )
                                    val c = h.lockCanvas()
                                    if (c != null) {
                                        c.drawColor(android.graphics.Color.TRANSPARENT, android.graphics.PorterDuff.Mode.CLEAR)
                                        h.unlockCanvasAndPost(c)
                                    }
                                } catch (_: Throwable) {}
                            }
                            override fun surfaceChanged(h: SurfaceHolder, format: Int, width: Int, height: Int) {
                                try {
                                    h.surface.setFrameRate(
                                        targetHz,
                                        Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,
                                        Surface.CHANGE_FRAME_RATE_ALWAYS
                                    )
                                } catch (_: Throwable) {}
                            }
                            override fun surfaceDestroyed(h: SurfaceHolder) = Unit
                        })
                    }
                    contentRoot.addView(sv, FrameLayout.LayoutParams(1, 1, Gravity.TOP or Gravity.START))
                    refreshRateVoterSurface = sv
                }
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                refreshRateVoterSurface?.holder?.surface?.takeIf { it.isValid }?.setFrameRate(
                    targetHz,
                    Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,
                    Surface.CHANGE_FRAME_RATE_ALWAYS
                )
            }
        } catch (_: Throwable) {}
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            enforceMaxRefreshRate()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        enforceMaxRefreshRate()

        lifecycleScope.launch {
            if (superUserViewModel.appList.isEmpty()) {
                superUserViewModel.fetchAppList()
            }
            if (moduleViewModel.moduleList.isEmpty()) {
                moduleViewModel.fetchModuleList()
            }
        }

        enableEdgeToEdge()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
        }

        val prefsInit = getSharedPreferences("settings", MODE_PRIVATE)
        try {
            amoledModeState.value = prefsInit.getBoolean("enable_amoled", false)
            uiThemeStyleState.value = UiThemeStyle.fromPreference(prefsInit.getString("ui_theme_style", null))
            navBarEnabled.value = prefsInit.getBoolean("enable_navbar", true)
            uiCustomizationState.value = UiCustomizationConfig.load(prefsInit)
        } catch (_: Exception) {}

        val isManager = Natives.isManager
        if (isManager) install()

        if ((intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) {
            intent.extras?.clear()
            intent = null
        }

        val requireBiometric = prefsInit.getBoolean("enable_biometric_lock", false)
        appLockState.value = savedInstanceState?.getBoolean("appLockState", requireBiometric) ?: requireBiometric

        if (intent != null) handleIntent(intent)

        setContent {
            Box(modifier = Modifier.fillMaxSize()) {
                val cust = uiCustomizationState.value
                CompositionLocalProvider(
                    LocalUpdateUiCustomization provides { transform -> updateUiCustomization(transform) }
                ) {
                    KernelSUTheme(
                        amoledMode = amoledModeState.value,
                        style = uiThemeStyleState.value,
                        customization = cust
                    ) {
                        var showSplash by remember {
                            mutableStateOf(cust.splashStyle != SplashAnimationStyle.NONE && savedInstanceState == null)
                        }

                        if (showSplash) {
                            SplashIntroOverlay(
                                style = cust.splashStyle,
                                locked = appLockState.value,
                                durationMs = cust.scaledDuration(
                                    when (cust.splashStyle) {
                                        SplashAnimationStyle.PULSE_GLOW -> 480
                                        SplashAnimationStyle.LIQUID_RIPPLE -> 560
                                        SplashAnimationStyle.CLASSIC_SPIN -> 820
                                        SplashAnimationStyle.NONE -> 40
                                    }
                                ),
                                onFinished = { showSplash = false }
                            )
                        } else {
                            LaunchedEffect(Unit) { enforceMaxRefreshRate() }
                            MainScaffoldContent()
                        }
                    }
                }

                AppLockOverlay(amoledModeState.value)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        window.decorView.post { enforceMaxRefreshRate() }
    }

    /**
     * Zero-recomposition Splash overlay: `progress.value` is read ONLY inside `graphicsLayer`.
     */
    @Composable
    private fun SplashIntroOverlay(
        style: SplashAnimationStyle,
        locked: Boolean,
        durationMs: Int,
        onFinished: () -> Unit
    ) {
        val progress = remember { Animatable(0f) }
        LaunchedEffect(locked, style) {
            if (style == SplashAnimationStyle.NONE) {
                onFinished()
                return@LaunchedEffect
            }
            if (!locked) {
                progress.animateTo(
                    targetValue = 1f,
                    animationSpec = tween(durationMillis = durationMs, easing = SmoothDecelerateEasing)
                )
                onFinished()
            }
        }

        val colors = MaterialTheme.colorScheme
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(colors.background),
            contentAlignment = Alignment.Center
        ) {
            when (style) {
                SplashAnimationStyle.LIQUID_RIPPLE -> {
                    Box(
                        modifier = Modifier
                            .size(210.dp)
                            .graphicsLayer {
                                val p = progress.value
                                val s = 0.45f + p * 1.15f
                                scaleX = s
                                scaleY = s
                                alpha = (1f - p) * 0.65f
                            }
                            .clip(CircleShape)
                            .border(BorderStroke(2.dp, colors.primary), CircleShape)
                    )
                    Box(
                        modifier = Modifier
                            .size(150.dp)
                            .graphicsLayer {
                                val p2 = (progress.value * 1.25f).coerceIn(0f, 1f)
                                val s = 0.55f + p2 * 0.85f
                                scaleX = s
                                scaleY = s
                                alpha = (1f - p2 * 0.7f) * 0.45f
                            }
                            .clip(CircleShape)
                            .background(
                                Brush.radialGradient(
                                    listOf(colors.primary.copy(alpha = 0.35f), Color.Transparent)
                                )
                            )
                    )
                    Icon(
                        painter = painterResource(R.drawable.ic_ksu_next),
                        contentDescription = null,
                        tint = colors.primary,
                        modifier = Modifier
                            .size(104.dp)
                            .graphicsLayer {
                                val p = progress.value
                                val s = 0.74f + 0.30f * sinBounce(p)
                                scaleX = s
                                scaleY = s
                                alpha = (1f - ((p - 0.85f).coerceAtLeast(0f) / 0.15f))
                            }
                    )
                }

                SplashAnimationStyle.PULSE_GLOW -> {
                    Box(
                        modifier = Modifier
                            .size(164.dp)
                            .graphicsLayer {
                                val p = progress.value
                                val s = 0.6f + 0.55f * p
                                scaleX = s
                                scaleY = s
                                alpha = 0.5f * (1f - p * 0.7f)
                            }
                            .clip(CircleShape)
                            .background(
                                Brush.radialGradient(
                                    listOf(colors.primary.copy(alpha = 0.42f), Color.Transparent)
                                )
                            )
                    )
                    Icon(
                        painter = painterResource(R.drawable.ic_ksu_next),
                        contentDescription = null,
                        tint = colors.primary,
                        modifier = Modifier
                            .size(108.dp)
                            .graphicsLayer {
                                val p = progress.value
                                val s = 0.76f + 0.26f * sinBounce(p)
                                scaleX = s
                                scaleY = s
                                alpha = ((0.35f + p * 0.85f).coerceAtMost(1f)) *
                                    (1f - ((p - 0.86f).coerceAtLeast(0f) / 0.14f))
                            }
                    )
                }

                SplashAnimationStyle.CLASSIC_SPIN, SplashAnimationStyle.NONE -> {
                    Icon(
                        painter = painterResource(R.drawable.ic_ksu_next),
                        contentDescription = null,
                        tint = colors.primary,
                        modifier = Modifier
                            .size(116.dp)
                            .graphicsLayer {
                                val p = progress.value
                                rotationZ = p * 360f * 3f
                                alpha = 1f - ((p - 0.86f).coerceAtLeast(0f) / 0.14f)
                            }
                    )
                }
            }
        }
    }

    private fun sinBounce(p: Float): Float {
        return kotlin.math.sin(p * Math.PI * 0.78).toFloat().coerceIn(0f, 1.15f)
    }

    @Composable
    private fun MainScaffoldContent() {
        val navController = rememberNavController()
        val snackBarHostState = remember { SnackbarHostState() }
        val currentDestination = navController.currentBackStackEntryAsState().value?.destination
        val bottomBarRoutes = remember {
            BottomBarDestination.entries.map { it.direction.route }.toSet()
        }
        val navigator = navController.rememberDestinationsNavigator()
        val fullFeatured = Natives.isFullFeatured()
        val cust = LocalUiCustomization.current

        val currentBackStackEntry by navController.currentBackStackEntryAsState()
        val currentRoute = currentBackStackEntry?.destination?.route

        val homeDestination = BottomBarDestination.entries.firstOrNull()
        val startRoute = homeDestination?.direction?.route

        if (homeDestination != null && startRoute != null) {
            BackHandler(enabled = currentRoute != startRoute && currentRoute in bottomBarRoutes) {
                navigator.navigate(homeDestination.direction) {
                    popUpTo(NavGraphs.root.startRoute) { saveState = true }
                    launchSingleTop = true
                    restoreState = true
                }
            }
        }

        val isScrollingDown = remember { mutableStateOf(false) }
        val scrollOffset = remember { mutableStateOf(0f) }
        val previousScrollOffset = remember { mutableStateOf(0f) }
        val lastValidNavbarSelection = remember { mutableStateOf(0) }

        LaunchedEffect(zipUri, navigateLoc, moduleActionId) {
            if (moduleActionId != null) {
                navigator.navigate(ExecuteModuleActionScreenDestination(moduleActionId!!))
                moduleActionId = null
            }

            if (!zipUri.isNullOrEmpty()) {
                val uris = zipUri!!
                val component = intent?.component?.className
                val flashIt = when {
                    component?.endsWith("FlashAnyKernel") == true -> FlashIt.FlashAnyKernel(uris.first())
                    uris.size == 1 && ZipUtils.isAnyKernel3Zip(applicationContext, uris.first()) ->
                        FlashIt.FlashAnyKernel(uris.first())
                    else -> FlashIt.FlashModules(uris)
                }
                navigator.navigate(FlashScreenDestination(flashIt = flashIt))
                zipUri = null
            }

            if (zipUri.isNullOrEmpty() && navigateLoc != null) {
                when (navigateLoc) {
                    NavigateLocation.SUPERUSER -> navigator.navigate(SuperUserScreenDestination) {
                        popUpTo(NavGraphs.root.startRoute) { saveState = true }
                        launchSingleTop = true
                        restoreState = true
                    }
                    NavigateLocation.MODULES -> navigator.navigate(ModuleScreenDestination) {
                        popUpTo(NavGraphs.root.startRoute) { saveState = true }
                        launchSingleTop = true
                        restoreState = true
                    }
                    NavigateLocation.SETTINGS -> navigator.navigate(SettingScreenDestination) {
                        popUpTo(NavGraphs.root.startRoute) { saveState = true }
                        launchSingleTop = true
                        restoreState = true
                    }
                    else -> Unit
                }
                navigateLoc = null
            }
        }

        val showBottomBar = when (currentDestination?.route) {
            FlashScreenDestination.route -> false
            ExecuteModuleActionScreenDestination.route -> false
            else -> !isScrollingDown.value && navBarEnabled.value
        }

        val contentHazeState = remember { HazeState() }
        val backdropHazeState = remember { HazeState() }
        val isGlassRoot = LocalUiThemeStyle.current == UiThemeStyle.LIQUID_GLASS

        val rememberedScrollState = remember {
            ScrollState(
                isScrollingDown = isScrollingDown,
                scrollOffset = scrollOffset,
                previousScrollOffset = previousScrollOffset,
            )
        }

        StyleBackdropContainer(backdropHazeState = backdropHazeState) {
            Scaffold(
                containerColor = if (isGlassRoot) Color.Transparent else MaterialTheme.colorScheme.background,
                contentWindowInsets = WindowInsets(0, 0, 0, 0)
            ) { innerPadding ->
                Box(modifier = Modifier.fillMaxSize()) {
                    CompositionLocalProvider(
                        LocalSnackbarHost provides snackBarHostState,
                        LocalScrollState provides rememberedScrollState,
                        LocalNavBarEnabled provides navBarEnabled,
                        LocalHazeState provides contentHazeState,
                        LocalBackdropHazeState provides backdropHazeState
                    ) {
                        val visibleDestinations = remember(fullFeatured) {
                            BottomBarDestination.entries.filter { fullFeatured || !it.rootRequired }
                        }

                        fun navigateToIndex(index: Int) {
                            val destination = visibleDestinations.getOrNull(index) ?: return
                            if (destination.direction.route == currentRoute) return
                            navigator.navigate(destination.direction) {
                                popUpTo(NavGraphs.root.startRoute) { saveState = true }
                                launchSingleTop = true
                                restoreState = true
                            }
                        }

                        val haptic = LocalHapticFeedback.current
                        val isRtl = LocalLayoutDirection.current == LayoutDirection.Rtl
                        val animationDirection = if (isRtl) -1 else 1
                        val dur = cust.scaledDuration(310)
                        val halfDur = (dur / 2).coerceAtLeast(40)

                        val hostModifier = Modifier
                            .padding(innerPadding)
                            .fillMaxSize()
                            .clip(androidx.compose.ui.graphics.RectangleShape)
                            .then(if (isGlassRoot) Modifier.hazeSource(state = contentHazeState) else Modifier)
                            .horizontalSwipeNavigator(
                                currentRoute = currentRoute,
                                destinations = visibleDestinations,
                                isRtl = isRtl,
                                onNavigate = {
                                    if (cust.hapticsEnabled) {
                                        haptic.performHapticFeedback(HapticFeedbackType.GestureEnd)
                                    }
                                    navigateToIndex(it)
                                }
                            )

                        fun computeSign(initialRoute: String?, targetRoute: String?, isPop: Boolean): Int {
                            val targetIndex = BottomBarDestination.entries.indexOfFirst { it.direction.route == targetRoute }
                            val initialIndex = BottomBarDestination.entries.indexOfFirst { it.direction.route == initialRoute }
                            return when {
                                targetIndex != -1 && initialIndex != -1 ->
                                    (if (targetIndex > initialIndex) 1 else -1) * animationDirection
                                isPop || (targetRoute in bottomBarRoutes && initialRoute !in bottomBarRoutes) ->
                                    -1 * animationDirection
                                else -> 1 * animationDirection
                            }
                        }

                        // Strictly symmetric DurationBasedAnimationSpec (`dur` == `dur` on both enter & exit)
                        // required by navigation-compose 2.9.1 SeekableTransitionState so screens NEVER freeze
                        // or stay double-mounted, and zero-overlap keyframes so transparent Liquid Glass screens never stack!
                        fun nonOverlappingFadeIn(totalMs: Int, midMs: Int): EnterTransition =
                            fadeIn(
                                animationSpec = keyframes {
                                    durationMillis = totalMs
                                    0f at 0
                                    0f at midMs
                                    1f at totalMs
                                }
                            )

                        fun nonOverlappingFadeOut(totalMs: Int, midMs: Int): ExitTransition =
                            fadeOut(
                                animationSpec = keyframes {
                                    durationMillis = totalMs
                                    1f at 0
                                    0f at midMs
                                    0f at totalMs
                                }
                            )

                        fun buildEnter(sign: Int): EnterTransition {
                            return when (cust.pageTransition) {
                                PageTransitionStyle.SPRING_SLIDE ->
                                    slideInHorizontally(
                                        initialOffsetX = { it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.VERTICAL_CASCADE ->
                                    slideInVertically(
                                        initialOffsetY = { it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.CUBE_3D ->
                                    slideInHorizontally(
                                        initialOffsetX = { it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + scaleIn(
                                        initialScale = 0.88f,
                                        transformOrigin = TransformOrigin(if (sign > 0) 0f else 1f, 0.5f),
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.SHARED_AXIS_Z ->
                                    scaleIn(
                                        initialScale = if (sign > 0) 0.93f else 1.06f,
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + nonOverlappingFadeIn(dur, halfDur)

                                PageTransitionStyle.LIQUID_FLOAT ->
                                    slideInVertically(
                                        initialOffsetY = { (it * 0.10f).toInt() },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + nonOverlappingFadeIn(dur, halfDur)

                                PageTransitionStyle.INSTANT ->
                                    nonOverlappingFadeIn(90, 45)
                            }
                        }

                        fun buildExit(sign: Int): ExitTransition {
                            return when (cust.pageTransition) {
                                PageTransitionStyle.SPRING_SLIDE ->
                                    slideOutHorizontally(
                                        targetOffsetX = { -it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.VERTICAL_CASCADE ->
                                    slideOutVertically(
                                        targetOffsetY = { -it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.CUBE_3D ->
                                    slideOutHorizontally(
                                        targetOffsetX = { -it * sign },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + scaleOut(
                                        targetScale = 0.88f,
                                        transformOrigin = TransformOrigin(if (sign > 0) 1f else 0f, 0.5f),
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    )

                                PageTransitionStyle.SHARED_AXIS_Z ->
                                    scaleOut(
                                        targetScale = if (sign > 0) 1.05f else 0.94f,
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + nonOverlappingFadeOut(dur, halfDur)

                                PageTransitionStyle.LIQUID_FLOAT ->
                                    slideOutVertically(
                                        targetOffsetY = { (-it * 0.08f).toInt() },
                                        animationSpec = tween(dur, easing = SmoothDecelerateEasing)
                                    ) + nonOverlappingFadeOut(dur, halfDur)

                                PageTransitionStyle.INSTANT ->
                                    nonOverlappingFadeOut(90, 45)
                            }
                        }

                        DestinationsNavHost(
                            modifier = hostModifier,
                            navGraph = NavGraphs.root,
                            navController = navController,
                            defaultTransitions = object : NavHostAnimatedDestinationStyle() {
                                override val enterTransition: AnimatedContentTransitionScope<NavBackStackEntry>.() -> EnterTransition = {
                                    buildEnter(computeSign(initialState.destination.route, targetState.destination.route, false))
                                }
                                override val exitTransition: AnimatedContentTransitionScope<NavBackStackEntry>.() -> ExitTransition = {
                                    buildExit(computeSign(initialState.destination.route, targetState.destination.route, false))
                                }
                                override val popEnterTransition: AnimatedContentTransitionScope<NavBackStackEntry>.() -> EnterTransition = {
                                    buildEnter(computeSign(initialState.destination.route, targetState.destination.route, true))
                                }
                                override val popExitTransition: AnimatedContentTransitionScope<NavBackStackEntry>.() -> ExitTransition = {
                                    buildExit(computeSign(initialState.destination.route, targetState.destination.route, true))
                                }
                            }
                        )
                    }

                    AnimatedVisibility(
                        visible = showBottomBar,
                        modifier = Modifier.align(Alignment.BottomCenter),
                        enter = slideInVertically(
                            initialOffsetY = { it },
                            animationSpec = spring(dampingRatio = 0.82f, stiffness = 560f)
                        ),
                        exit = slideOutVertically(
                            targetOffsetY = { it },
                            animationSpec = tween(180, easing = SmoothDecelerateEasing)
                        )
                    ) {
                        BottomBar(navController, lastValidNavbarSelection)
                    }
                }
            }
        }
    }

    @Composable
    private fun AppLockOverlay(amoledMode: Boolean) {
        if (appLockState.value) {
            KernelSUTheme(
                amoledMode = amoledMode,
                style = uiThemeStyleState.value,
                customization = uiCustomizationState.value
            ) {
                Surface(modifier = Modifier.fillMaxSize()) {
                    val lifecycleOwner = androidx.lifecycle.compose.LocalLifecycleOwner.current
                    var isPromptShowing by remember { mutableStateOf(false) }
                    DisposableEffect(lifecycleOwner) {
                        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
                            if (event == androidx.lifecycle.Lifecycle.Event.ON_RESUME) {
                                val prefs = getSharedPreferences("settings", MODE_PRIVATE)
                                val timeout = prefs.getLong("app_lock_timeout", 60000L)
                                if (!AppLockManager.shouldPrompt(timeout)) {
                                    appLockState.value = false
                                    pendingIntent?.let {
                                        handleIntent(it)
                                        pendingIntent = null
                                    }
                                    return@LifecycleEventObserver
                                }

                                if (!isPromptShowing) {
                                    isPromptShowing = true
                                    BiometricAuthenticator(this@MainActivity)
                                        .authenticate(
                                            title = getString(R.string.biometric_prompt_subtitle),
                                            subtitle = null,
                                            onSuccess = {
                                                isPromptShowing = false
                                                appLockState.value = false
                                                AppLockManager.unlock()
                                                pendingIntent?.let {
                                                    handleIntent(it)
                                                    pendingIntent = null
                                                }
                                            },
                                            onError = {
                                                isPromptShowing = false
                                                Toast.makeText(
                                                    this@MainActivity,
                                                    getString(R.string.auth_failed, it),
                                                    Toast.LENGTH_SHORT
                                                ).show()
                                                finish()
                                            }
                                        )
                                }
                            }
                        }
                        lifecycleOwner.lifecycle.addObserver(observer)
                        onDispose {
                            lifecycleOwner.lifecycle.removeObserver(observer)
                        }
                    }
                }
            }
        }
    }

    fun updateUiCustomization(transform: (UiCustomizationConfig) -> UiCustomizationConfig) {
        val next = transform(uiCustomizationState.value)
        uiCustomizationState.value = next
        try {
            next.save(getSharedPreferences("settings", MODE_PRIVATE))
        } catch (_: Exception) {}
    }

    fun setAmoledMode(enabled: Boolean) {
        try {
            getSharedPreferences("settings", MODE_PRIVATE).edit()
                .putBoolean("enable_amoled", enabled).apply()
        } catch (_: Exception) {}
        amoledModeState.value = enabled
    }

    fun setUiThemeStyle(style: UiThemeStyle) {
        try {
            getSharedPreferences("settings", MODE_PRIVATE).edit()
                .putString("ui_theme_style", style.preferenceValue).apply()
        } catch (_: Exception) {}
        uiThemeStyleState.value = style
    }

    fun setNavBarEnabled(enabled: Boolean) {
        try {
            getSharedPreferences("settings", MODE_PRIVATE).edit()
                .putBoolean("enable_navbar", enabled).apply()
        } catch (_: Exception) {}
        navBarEnabled.value = enabled
    }

    override fun onStart() {
        super.onStart()
        AppLockManager.onActivityStart()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIntent(intent)
        setIntent(intent)
    }

    override fun onStop() {
        super.onStop()
        AppLockManager.onActivityStop(this)
        val prefsInit = getSharedPreferences("settings", MODE_PRIVATE)
        if (prefsInit.getBoolean("enable_biometric_lock", false)) {
            appLockState.value = true
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("appLockState", appLockState.value)
    }

    private fun handleIntent(intent: Intent) {
        if (appLockState.value) {
            pendingIntent = intent
            return
        }
        val shortcutType = intent.getStringExtra("shortcut_type")
        if (shortcutType == "module_action") {
            moduleActionId = intent.getStringExtra("module_id")
        }

        when (intent.action) {
            Intent.ACTION_VIEW -> {
                zipUri =
                    intent.data?.let { arrayListOf(it) }
                        ?: if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            intent.getParcelableArrayListExtra("uris", Uri::class.java)
                        } else {
                            @Suppress("DEPRECATION")
                            intent.getParcelableArrayListExtra("uris")
                        }
            }

            "ACTION_SETTINGS" -> navigateLoc = NavigateLocation.SETTINGS
            "ACTION_SUPERUSER" -> navigateLoc = NavigateLocation.SUPERUSER
            "ACTION_MODULES" -> navigateLoc = NavigateLocation.MODULES
            else -> Unit
        }
    }
}

@Composable
private fun BottomBar(
    navController: NavHostController,
    lastValidSelection: MutableState<Int>
) {
    val navigator = navController.rememberDestinationsNavigator()
    val fullFeatured = Natives.isFullFeatured()

    val visibleDestinations = remember(fullFeatured) {
        BottomBarDestination.entries.filter { fullFeatured || !it.rootRequired }
    }

    val currentBackStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = currentBackStackEntry?.destination?.route

    val isOnBackStack = visibleDestinations.map { destination ->
        navController.isRouteOnBackStackAsState(destination.direction).value
    }

    val selectedIndex = run {
        val exactMatch = visibleDestinations.indexOfFirst { it.direction.route == currentRoute }
        if (exactMatch != -1) exactMatch
        else isOnBackStack.indexOfLast { it }
    }

    if (selectedIndex != -1) lastValidSelection.value = selectedIndex
    val effectiveSelectedIndex = if (selectedIndex != -1) selectedIndex else lastValidSelection.value

    fun navigateToIndex(index: Int) {
        val destination = visibleDestinations.getOrNull(index) ?: return
        if (destination.direction.route == currentRoute) return
        navigator.navigate(destination.direction) {
            popUpTo(NavGraphs.root.startRoute) { saveState = true }
            launchSingleTop = true
            restoreState = true
        }
    }

    StyleNavigation(
        items = visibleDestinations.mapIndexed { index, destination ->
            (if (index == effectiveSelectedIndex) destination.iconSelected else destination.iconNotSelected) to stringResource(destination.label)
        },
        selectedIndex = effectiveSelectedIndex,
        onSelect = { navigateToIndex(it) }
    )
}
