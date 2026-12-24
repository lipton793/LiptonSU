package com.rifsxd.ksunext.ui.screen

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import com.rifsxd.ksunext.R
import com.rifsxd.ksunext.ksuApp
import com.rifsxd.ksunext.ui.component.FlightRecorderPanel
import com.rifsxd.ksunext.ui.theme.*
import com.rifsxd.ksunext.ui.util.WorkbenchStrings
import com.rifsxd.ksunext.ui.util.rememberWorkbenchStrings
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.coroutines.resume
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.DateFormat
import java.util.Date

private fun wbQuote(value: String) = "'" + value.replace("'", "'\\''") + "'"
private fun JSONArray?.objects() = if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }
private fun JSONArray?.strings() = if (this == null) emptyList() else (0 until length()).map { optString(it) }

private fun extractJson(raw: String): JSONObject {
    val start = raw.indexOf('{')
    val end = raw.lastIndexOf('}')
    check(start >= 0 && end >= start) { raw.take(260).ifBlank { "Empty daemon response" } }
    return JSONObject(raw.substring(start, end + 1))
}

private suspend fun execRootAsync(cmd: String, timeoutMs: Long = 12_000L): Shell.Result =
    withTimeout(timeoutMs) {
        suspendCancellableCoroutine { cont ->
            val out = ArrayList<String>()
            val err = ArrayList<String>()
            Shell.cmd("$cmd </dev/null").to(out, err).submit { res ->
                if (cont.isActive) cont.resume(res)
            }
        }
    }

private suspend fun workbenchCommand(
    strings: WorkbenchStrings,
    command: String,
    input: String? = null,
    timeoutMs: Long = 12_000L
): JSONObject {
    var temporary: File? = null
    try {
        val arguments = if (input != null) {
            temporary = withContext(Dispatchers.IO) {
                File.createTempFile("workbench-", ".json", ksuApp.cacheDir).also { it.writeText(input) }
            }
            "$command ${wbQuote(temporary!!.absolutePath)}"
        } else command
        val daemon = wbQuote(ksuApp.applicationInfo.nativeLibraryDir + "/liblsud.so")
        val result = execRootAsync("$daemon workbench $arguments", timeoutMs)
        check(result.isSuccess) {
            result.err.joinToString("\n").ifBlank {
                result.out.joinToString("\n").ifBlank { strings.text(R.string.workbench_error_code, result.code) }
            }
        }
        return extractJson(result.out.joinToString("\n"))
    } finally {
        withContext(Dispatchers.IO) { temporary?.delete() }
    }
}

private fun shortTime(locale: java.util.Locale, ms: Long): String =
    if (ms > 0) DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT, locale).format(Date(ms)) else "—"

@Composable
private fun SectionCard(
    icon: ImageVector,
    badgeColor: Color,
    title: String,
    subtitle: String? = null,
    trailing: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    StyleCard(Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(horizontal = 18.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .background(badgeColor.copy(alpha = 0.18f)),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(icon, contentDescription = null, tint = badgeColor, modifier = Modifier.size(18.dp))
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    if (!subtitle.isNullOrBlank()) {
                        Text(
                            subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                trailing?.invoke()
            }
            content()
        }
    }
}

@Composable
private fun StatusPill(text: String, color: Color) {
    Surface(
        shape = RoundedCornerShape(50),
        color = color.copy(alpha = 0.16f)
    ) {
        Text(
            text = text,
            color = color,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Destination<RootGraph>
@Composable
fun WorkbenchScreen(navigator: DestinationsNavigator) {
    val strings = rememberWorkbenchStrings()
    val style = LocalUiThemeStyle.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val isGlass = style == UiThemeStyle.LIQUID_GLASS

    var tab by rememberSaveable { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    var initialLoading by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<JSONObject?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var notice by remember { mutableStateOf<String?>(null) }

    // Tab 0: Guard (Bootloop Protect + One-shot Root)
    var showAppPicker by remember { mutableStateOf(false) }
    var candidateApps by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var appSearch by rememberSaveable { mutableStateOf("") }
    var oneshotTtl by rememberSaveable { mutableIntStateOf(300) }

    // Tab 1: IDChecker (ZIP SHA256 + Installed Integrity)
    var expectedHash by rememberSaveable { mutableStateOf("") }
    var zipReport by remember { mutableStateOf<JSONObject?>(null) }
    var labConflictCount by remember { mutableIntStateOf(0) }
    var pickedZipName by rememberSaveable { mutableStateOf<String?>(null) }
    var installedReport by remember { mutableStateOf<JSONObject?>(null) }

    // Tab 2: Rollback & Module Sets
    var expandedRollbackId by rememberSaveable { mutableStateOf<String?>(null) }
    var newSetName by rememberSaveable { mutableStateOf("") }

    // Tab 3: History (Zero-jitter dedicated state — NEVER puts `busy` in LaunchedEffect keys!)
    var ledger by remember { mutableStateOf<JSONObject?>(null) }
    var ledgerFetched by remember { mutableStateOf(false) }
    var ledgerRefreshing by remember { mutableStateOf(false) }

    suspend fun reloadStatus() {
        status = workbenchCommand(strings, "status")
    }

    suspend fun reloadLedgerQuiet() {
        ledgerRefreshing = true
        try {
            ledger = workbenchCommand(strings, "ledger")
        } catch (e: TimeoutCancellationException) {
            error = "lsud timeout (12s)"
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message
        } finally {
            ledgerRefreshing = false
        }
    }

    fun runAction(refreshHistory: Boolean = false, block: suspend () -> String?) {
        if (busy) return
        scope.launch {
            busy = true
            error = null
            notice = null
            try {
                val msg = block()
                reloadStatus()
                if (refreshHistory || ledgerFetched) {
                    ledger = workbenchCommand(strings, "ledger")
                }
                notice = msg
            } catch (e: TimeoutCancellationException) {
                error = "lsud timeout (12s)"
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                error = e.message ?: strings.text(R.string.workbench_unknown_error)
            } finally {
                busy = false
            }
        }
    }

    // Initial non-blocking load — never sets `busy = true`, so UI controls are never locked out!
    LaunchedEffect(Unit) {
        initialLoading = true
        try {
            reloadStatus()
        } catch (e: TimeoutCancellationException) {
            error = "lsud status timeout (12s)"
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message
        } finally {
            initialLoading = false
        }
    }

    // Zero-jitter History auto-load: keyed ONLY on `tab`! Never cancels itself when `busy` changes!
    LaunchedEffect(tab) {
        if (tab == 3 && !ledgerFetched) {
            ledgerFetched = true
            reloadLedgerQuiet()
        }
    }

    val zipPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && !busy) {
            scope.launch {
                busy = true
                error = null
                notice = null
                var tempZip: File? = null
                try {
                    val (file, displayName) = withContext(Dispatchers.IO) {
                        val tmp = File.createTempFile("idcheck-", ".zip", context.cacheDir)
                        checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                            tmp.outputStream().use { out -> input.copyTo(out) }
                        }
                        var name = "module.zip"
                        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                            if (c.moveToFirst()) name = c.getString(0)?.take(120) ?: name
                        }
                        tmp to name
                    }
                    tempZip = file
                    pickedZipName = displayName
                    val expArg = expectedHash.trim().takeIf { it.isNotEmpty() }?.let { " --expected ${wbQuote(it)}" } ?: ""
                    zipReport = workbenchCommand(strings, "idcheck-zip ${wbQuote(file.absolutePath)}$expArg", timeoutMs = 45_000L)
                    val lab = runCatching { workbenchCommand(strings, "lab-analyze ${wbQuote(file.absolutePath)}", timeoutMs = 30_000L) }.getOrNull()
                    labConflictCount = lab?.optJSONArray("conflicts")?.objects()?.count { it.optBoolean("active", true) } ?: 0
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    error = e.message
                } finally {
                    tempZip?.delete()
                    busy = false
                }
            }
        }
    }

    val bootDaemonReady = status?.optBoolean("boot_daemon_ready", true) ?: true
    val bootloop = status?.optJSONObject("bootloop")
    val oneshot = status?.optJSONObject("oneshot")
    val rollbackObj = status?.optJSONObject("rollback")
    val setsObj = status?.optJSONObject("sets")

    val tabTitles = listOf(
        stringResource(R.string.wb_tab_guard),
        stringResource(R.string.wb_tab_verify),
        stringResource(R.string.wb_tab_rollback),
        strings.text(R.string.workbench_history)
    )

    Scaffold(
        containerColor = if (isGlass) Color.Transparent else MaterialTheme.colorScheme.background,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = if (isGlass) Color.Transparent else MaterialTheme.colorScheme.background,
                    scrolledContainerColor = if (isGlass) Color.Transparent else MaterialTheme.colorScheme.surfaceContainer
                ),
                title = {
                    Text(
                        text = strings.text(R.string.workbench_title),
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.SemiBold
                    )
                },
                navigationIcon = {
                    IconButton(onClick = { navigator.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null)
                    }
                },
                actions = {
                    // Fixed-size slot in TopAppBar so loading indicator NEVER shifts page layout!
                    Box(modifier = Modifier.size(40.dp), contentAlignment = Alignment.Center) {
                        if (busy || initialLoading || ledgerRefreshing) {
                            CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                        } else {
                            IconButton(onClick = {
                                runAction(refreshHistory = (tab == 3)) { null }
                            }) {
                                Icon(Icons.Filled.Refresh, contentDescription = null, modifier = Modifier.size(20.dp))
                            }
                        }
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            // Fixed non-scrolling 4-tab bar (clean & stable, zero horizontal bounce)
            TabRow(
                selectedTabIndex = tab,
                containerColor = if (isGlass) Color.Transparent else MaterialTheme.colorScheme.background,
                divider = {
                    HorizontalDivider(
                        thickness = 0.5.dp,
                        color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f)
                    )
                }
            ) {
                tabTitles.forEachIndexed { index, label ->
                    Tab(
                        selected = tab == index,
                        onClick = { tab = index },
                        text = {
                            Text(
                                text = label,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                fontWeight = if (tab == index) FontWeight.SemiBold else FontWeight.Normal
                            )
                        }
                    )
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                if (!bootDaemonReady) {
                    StyleCard(Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = stringResource(R.string.wb_daemon_sync_needed),
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.weight(1f)
                            )
                            FilledTonalButton(
                                enabled = !busy,
                                onClick = { runAction { workbenchCommand(strings, "daemon-sync"); null } }
                            ) {
                                Text(strings.text(R.string.workbench_finish_updating))
                            }
                        }
                    }
                }

                error?.let { msg ->
                    Surface(
                        shape = RoundedCornerShape(14.dp),
                        color = MaterialTheme.colorScheme.errorContainer
                    ) {
                        Text(
                            text = msg,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.fillMaxWidth().padding(12.dp)
                        )
                    }
                }

                notice?.let { msg ->
                    Surface(
                        shape = RoundedCornerShape(14.dp),
                        color = MaterialTheme.colorScheme.primaryContainer
                    ) {
                        Text(
                            text = msg,
                            color = MaterialTheme.colorScheme.onPrimaryContainer,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.fillMaxWidth().padding(12.dp)
                        )
                    }
                }

                when (tab) {
                    // ==================== TAB 0: GUARD ====================
                    0 -> {
                        val cfg = bootloop?.optJSONObject("config")
                        val st = bootloop?.optJSONObject("state")
                        val quar = bootloop?.optJSONObject("quarantine")
                        val bpEnabled = cfg?.optBoolean("enabled", true) ?: true
                        val bpMode = cfg?.optString("mode", "smart") ?: "smart"
                        val bpThreshold = cfg?.optInt("max_failed_boots", 3) ?: 3
                        val bpTimeout = cfg?.optInt("boot_timeout_secs", 120) ?: 120
                        val pendingBoots = st?.optInt("pending_boots", 0) ?: 0
                        val quarActive = quar?.optBoolean("active", false) ?: false
                        val quarModules = quar?.optJSONArray("modules").strings()

                        fun updateBootloop(patch: JSONObject) {
                            runAction {
                                workbenchCommand(strings, "bootloop-config", patch.toString())
                                null
                            }
                        }

                        SectionCard(
                            icon = Icons.Filled.Shield,
                            badgeColor = HyperEmerald,
                            title = "Bootloop Protect",
                            subtitle = stringResource(R.string.wb_bp_status_line, pendingBoots, bpThreshold),
                            trailing = {
                                Switch(
                                    checked = bpEnabled,
                                    enabled = !busy,
                                    onCheckedChange = { updateBootloop(JSONObject().put("enabled", it)) }
                                )
                            }
                        ) {
                            if (quarActive && quarModules.isNotEmpty()) {
                                Surface(
                                    shape = RoundedCornerShape(14.dp),
                                    color = MaterialTheme.colorScheme.errorContainer
                                ) {
                                    Column(
                                        modifier = Modifier.fillMaxWidth().padding(12.dp),
                                        verticalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Text(
                                            text = stringResource(R.string.wb_bp_quarantined, quarModules.joinToString(", ")),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onErrorContainer,
                                            fontWeight = FontWeight.Medium
                                        )
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            Button(
                                                enabled = !busy,
                                                onClick = {
                                                    runAction(refreshHistory = true) {
                                                        workbenchCommand(strings, "bootloop-restore")
                                                        context.getString(R.string.wb_bp_restored)
                                                    }
                                                }
                                            ) { Text(stringResource(R.string.wb_bp_restore_btn)) }
                                            TextButton(
                                                enabled = !busy,
                                                onClick = {
                                                    runAction {
                                                        workbenchCommand(strings, "bootloop-clear")
                                                        null
                                                    }
                                                }
                                            ) { Text(stringResource(R.string.flight_recorder_clear)) }
                                        }
                                    }
                                }
                            }

                            Row(
                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                FilterChip(
                                    selected = bpMode == "smart",
                                    onClick = { updateBootloop(JSONObject().put("mode", "smart")) },
                                    label = { Text(stringResource(R.string.wb_bp_mode_smart)) }
                                )
                                FilterChip(
                                    selected = bpMode == "disable_all",
                                    onClick = { updateBootloop(JSONObject().put("mode", "disable_all")) },
                                    label = { Text(stringResource(R.string.wb_bp_mode_all)) }
                                )
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(stringResource(R.string.wb_bp_threshold), style = MaterialTheme.typography.bodySmall)
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    listOf(2, 3, 4).forEach { n ->
                                        FilterChip(
                                            selected = bpThreshold == n,
                                            onClick = { updateBootloop(JSONObject().put("max_failed_boots", n)) },
                                            label = { Text("${n}x") }
                                        )
                                    }
                                }
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(stringResource(R.string.wb_bp_timeout), style = MaterialTheme.typography.bodySmall)
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    listOf(90, 120, 180).forEach { sec ->
                                        FilterChip(
                                            selected = bpTimeout == sec,
                                            onClick = { updateBootloop(JSONObject().put("boot_timeout_secs", sec)) },
                                            label = { Text("${sec}s") }
                                        )
                                    }
                                }
                            }
                        }

                        // One-shot Root card
                        val activeGrants = oneshot?.optJSONArray("active").objects()
                        val historyGrants = oneshot?.optJSONArray("history").objects()

                        SectionCard(
                            icon = Icons.Filled.Bolt,
                            badgeColor = HyperOrange,
                            title = "One-shot Root",
                            subtitle = stringResource(R.string.wb_oneshot_sub)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    listOf(60 to "1m", 300 to "5m", 900 to "15m").forEach { (sec, lbl) ->
                                        FilterChip(
                                            selected = oneshotTtl == sec,
                                            onClick = { oneshotTtl = sec },
                                            label = { Text(lbl) }
                                        )
                                    }
                                }
                                Button(
                                    enabled = !busy,
                                    onClick = {
                                        scope.launch {
                                            busy = true
                                            try {
                                                val res = workbenchCommand(strings, "oneshot-apps")
                                                candidateApps = res.optJSONArray("apps").objects()
                                                appSearch = ""
                                                showAppPicker = true
                                            } catch (e: CancellationException) { throw e }
                                            catch (e: Exception) { error = e.message }
                                            finally { busy = false }
                                        }
                                    }
                                ) {
                                    Text(stringResource(R.string.wb_oneshot_grant_btn))
                                }
                            }

                            activeGrants.forEach { g ->
                                val pkg = g.optString("package")
                                val uid = g.optInt("uid")
                                Surface(
                                    shape = RoundedCornerShape(12.dp),
                                    color = MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.55f)
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween
                                    ) {
                                        Column(Modifier.weight(1f)) {
                                            Text(pkg, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                            Text("UID $uid · ${shortTime(strings.locale, g.optLong("expires_unix_ms"))}",
                                                style = MaterialTheme.typography.labelSmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                                        }
                                        TextButton(
                                            enabled = !busy,
                                            onClick = {
                                                runAction(refreshHistory = true) {
                                                    workbenchCommand(strings, "oneshot-revoke $uid")
                                                    null
                                                }
                                            }
                                        ) {
                                            Text(strings.text(R.string.workbench_cancel))
                                        }
                                    }
                                }
                            }

                            if (historyGrants.isNotEmpty()) {
                                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    historyGrants.take(3).forEach { h ->
                                        val stTag = when (h.optString("status")) {
                                            "consumed" -> "1/1 OK"
                                            "expired" -> "TTL"
                                            else -> "✕"
                                        }
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween
                                        ) {
                                            Text(
                                                h.optString("package"),
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier.weight(1f)
                                            )
                                            Text(
                                                stTag,
                                                style = MaterialTheme.typography.labelSmall,
                                                color = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ==================== TAB 1: IDCHECKER ====================
                    1 -> {
                        SectionCard(
                            icon = Icons.Filled.Verified,
                            badgeColor = HyperBlue,
                            title = "Module SHA256 IDChecker",
                            subtitle = pickedZipName ?: stringResource(R.string.wb_idcheck_sub)
                        ) {
                            OutlinedTextField(
                                value = expectedHash,
                                onValueChange = { expectedHash = it },
                                label = { Text(stringResource(R.string.wb_idcheck_expected_hint)) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth()
                            )
                            Button(
                                enabled = !busy,
                                modifier = Modifier.fillMaxWidth(),
                                onClick = { zipPicker.launch(arrayOf("application/zip", "application/octet-stream", "*/*")) }
                            ) {
                                Icon(Icons.Filled.FolderOpen, contentDescription = null, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(8.dp))
                                Text(stringResource(R.string.wb_idcheck_pick_zip))
                            }

                            zipReport?.let { rep ->
                                val verdict = rep.optString("verdict", "clean")
                                val sha = rep.optString("sha256")
                                val idObj = rep.optJSONObject("identity")
                                val sigObj = rep.optJSONObject("signatures")
                                val abiObj = rep.optJSONObject("abi")
                                val secObj = rep.optJSONObject("security")

                                val (vLabel, vColor) = when (verdict) {
                                    "verified" -> stringResource(R.string.wb_verdict_verified) to HyperEmerald
                                    "clean" -> stringResource(R.string.wb_verdict_clean) to HyperBlue
                                    "warning" -> stringResource(R.string.wb_verdict_warning) to HyperOrange
                                    else -> stringResource(R.string.wb_verdict_failed) to HyperCoral
                                }

                                HorizontalDivider(thickness = 0.5.dp)
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            text = idObj?.optString("name")?.takeIf { it.isNotBlank() }
                                                ?: idObj?.optString("id").orEmpty().ifBlank { "ZIP" },
                                            fontWeight = FontWeight.SemiBold
                                        )
                                        val metaLine = listOfNotNull(
                                            idObj?.optString("id")?.takeIf { it.isNotBlank() },
                                            idObj?.optString("version")?.takeIf { it.isNotBlank() },
                                            idObj?.optString("author")?.takeIf { it.isNotBlank() }
                                        ).joinToString(" · ")
                                        if (metaLine.isNotEmpty()) {
                                            Text(metaLine, style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                                        }
                                    }
                                    StatusPill(vLabel, vColor)
                                }

                                // Copyable SHA-256 box
                                Surface(
                                    shape = RoundedCornerShape(10.dp),
                                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                                    modifier = Modifier.fillMaxWidth().clickable {
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("SHA-256", sha))
                                        Toast.makeText(context, "SHA-256 copied", Toast.LENGTH_SHORT).show()
                                    }
                                ) {
                                    SelectionContainer {
                                        Text(
                                            text = "SHA-256: $sha",
                                            fontFamily = FontFamily.Monospace,
                                            fontSize = 11.5.sp,
                                            modifier = Modifier.padding(10.dp)
                                        )
                                    }
                                }

                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    val crcOk = rep.optBoolean("crc32_ok", false)
                                    StatusPill(if (crcOk) "CRC32 OK" else "CRC32 ERR", if (crcOk) HyperEmerald else HyperCoral)

                                    if (!rep.isNull("expected_match")) {
                                        val m = rep.optBoolean("expected_match")
                                        StatusPill(if (m) "SHA256 MATCH" else "SHA256 MISMATCH", if (m) HyperEmerald else HyperCoral)
                                    }
                                    val mfCount = sigObj?.optInt("manifest_verified_files", 0) ?: 0
                                    val scCount = sigObj?.optInt("sidecar_verified_files", 0) ?: 0
                                    if (sigObj?.optBoolean("has_cert_block") == true || mfCount > 0 || scCount > 0) {
                                        StatusPill("SIG/HASH: ${mfCount + scCount}", HyperPurple)
                                    }
                                    val arm64Count = abiObj?.optInt("arm64_elf_count", 0) ?: 0
                                    if (arm64Count > 0) {
                                        StatusPill("ARM64 ELF: $arm64Count", HyperCyan)
                                    }
                                    if (labConflictCount > 0) {
                                        StatusPill("CONFLICTS: $labConflictCount", HyperOrange)
                                    }
                                }

                                val issues = buildList {
                                    rep.optJSONArray("corrupt_entries").strings().forEach { add("CRC: $it") }
                                    abiObj?.optJSONArray("foreign_elfs").strings().forEach { add("ABI: $it") }
                                    secObj?.optJSONArray("path_traversal").strings().forEach { add("Path: $it") }
                                    secObj?.optJSONArray("suid_entries").strings().forEach { add("SUID: $it") }
                                    secObj?.optJSONArray("raw_boot_writes").strings().forEach { add("Boot write: $it") }
                                    if (idObj?.optBoolean("author_changed") == true) add(context.getString(R.string.wb_warn_author_changed))
                                    if (idObj?.optBoolean("downgrade_detected") == true) add(context.getString(R.string.wb_warn_downgrade))
                                }
                                if (issues.isNotEmpty()) {
                                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                        issues.take(8).forEach { w ->
                                            Text("• $w", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                                        }
                                    }
                                }
                            }
                        }

                        // Installed modules tamper verification
                        SectionCard(
                            icon = Icons.Filled.FactCheck,
                            badgeColor = HyperCyan,
                            title = stringResource(R.string.wb_installed_check_title)
                        ) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FilledTonalButton(
                                    enabled = !busy,
                                    modifier = Modifier.weight(1f),
                                    onClick = {
                                        scope.launch {
                                            busy = true
                                            try {
                                                installedReport = workbenchCommand(strings, "idcheck-installed")
                                            } catch (e: CancellationException) { throw e }
                                            catch (e: Exception) { error = e.message }
                                            finally { busy = false }
                                        }
                                    }
                                ) { Text(stringResource(R.string.wb_check_btn)) }

                                OutlinedButton(
                                    enabled = !busy,
                                    onClick = {
                                        scope.launch {
                                            busy = true
                                            try {
                                                workbenchCommand(strings, "idcheck-baseline")
                                                installedReport = workbenchCommand(strings, "idcheck-installed")
                                            } catch (e: CancellationException) { throw e }
                                            catch (e: Exception) { error = e.message }
                                            finally { busy = false }
                                        }
                                    }
                                ) { Text(stringResource(R.string.wb_baseline_btn)) }
                            }

                            installedReport?.optJSONArray("modules").objects().forEach { m ->
                                val st = m.optString("status")
                                val modCount = m.optJSONArray("modified")?.length() ?: 0
                                val (pillTxt, pillCol) = when (st) {
                                    "intact" -> "OK" to HyperEmerald
                                    "tampered" -> "Δ $modCount" to HyperCoral
                                    else -> "—" to MaterialTheme.colorScheme.outline
                                }
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(m.optString("name"), style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                        Text("${m.optString("id")} · ${m.optString("version")}",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                    StatusPill(pillTxt, pillCol)
                                }
                            }
                        }
                    }

                    // ==================== TAB 2: ROLLBACK & SETS ====================
                    2 -> {
                        val rbModules = rollbackObj?.optJSONArray("modules").objects()

                        SectionCard(
                            icon = Icons.Filled.History,
                            badgeColor = HyperPurple,
                            title = "Module Rollback",
                            subtitle = stringResource(R.string.wb_rollback_sub),
                            trailing = {
                                FilledTonalButton(
                                    enabled = !busy,
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                    onClick = {
                                        runAction(refreshHistory = true) {
                                            workbenchCommand(strings, "rollback-snapshot")
                                            context.getString(R.string.wb_snapshot_saved)
                                        }
                                    }
                                ) {
                                    Text(stringResource(R.string.wb_snapshot_btn), fontSize = 12.sp)
                                }
                            }
                        ) {
                            if (rbModules.isEmpty()) {
                                Text(
                                    strings.text(R.string.workbench_no_modules_installed),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            rbModules.forEach { mod ->
                                val modId = mod.optString("id")
                                val modName = mod.optString("name")
                                val curVer = mod.optString("current_version")
                                val pendingVer = mod.optString("pending_version").takeIf { it.isNotBlank() && it != "null" }
                                val versions = mod.optJSONArray("versions").objects()
                                val isExpanded = expandedRollbackId == modId

                                Surface(
                                    shape = RoundedCornerShape(14.dp),
                                    color = MaterialTheme.colorScheme.surfaceContainerLow,
                                    modifier = Modifier.fillMaxWidth().clickable {
                                        expandedRollbackId = if (isExpanded) null else modId
                                    }
                                ) {
                                    Column(
                                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                        verticalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically
                                        ) {
                                            Column(Modifier.weight(1f)) {
                                                Text(modName, fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.bodyMedium)
                                                val sub = buildString {
                                                    append(curVer.ifBlank { modId })
                                                    if (pendingVer != null) append(" → $pendingVer (reboot)")
                                                }
                                                Text(sub, style = MaterialTheme.typography.labelSmall,
                                                    color = if (pendingVer != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                                            }
                                            StatusPill("${versions.size}", HyperPurple)
                                        }

                                        AnimatedVisibility(visible = isExpanded) {
                                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                                if (versions.isEmpty()) {
                                                    Text(
                                                        stringResource(R.string.wb_no_snapshots_yet),
                                                        style = MaterialTheme.typography.bodySmall,
                                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                                    )
                                                }
                                                versions.forEach { v ->
                                                    val seq = v.optLong("seq")
                                                    val isCurrent = v.optBoolean("is_current", false)
                                                    Row(
                                                        modifier = Modifier.fillMaxWidth(),
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        horizontalArrangement = Arrangement.SpaceBetween
                                                    ) {
                                                        Column(Modifier.weight(1f)) {
                                                            Text(
                                                                text = "${v.optString("version")} (#${v.optLong("version_code")})",
                                                                style = MaterialTheme.typography.bodySmall,
                                                                fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Normal
                                                            )
                                                            Text(
                                                                text = shortTime(strings.locale, v.optLong("created_unix_ms")),
                                                                style = MaterialTheme.typography.labelSmall,
                                                                color = MaterialTheme.colorScheme.onSurfaceVariant
                                                            )
                                                        }
                                                        if (isCurrent) {
                                                            StatusPill(stringResource(R.string.wb_current_badge), HyperEmerald)
                                                        } else {
                                                            Row(verticalAlignment = Alignment.CenterVertically) {
                                                                TextButton(
                                                                    enabled = !busy,
                                                                    onClick = {
                                                                        runAction(refreshHistory = true) {
                                                                            workbenchCommand(strings, "rollback-restore ${wbQuote(modId)} $seq")
                                                                            context.getString(R.string.wb_rollback_staged_reboot, v.optString("version"))
                                                                        }
                                                                    }
                                                                ) { Text(stringResource(R.string.wb_rollback_btn)) }

                                                                IconButton(
                                                                    enabled = !busy,
                                                                    onClick = {
                                                                        runAction {
                                                                            workbenchCommand(strings, "rollback-delete ${wbQuote(modId)} $seq")
                                                                            null
                                                                        }
                                                                    }
                                                                ) {
                                                                    Icon(Icons.Filled.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Compact Module Sets card
                        val profiles = setsObj?.optJSONArray("profiles").objects()
                        val pendingSet = setsObj?.optJSONObject("pending")
                        val modulesMap = setsObj?.optJSONObject("modules")
                        val activeIds = modulesMap?.keys()?.asSequence()?.filter { modulesMap.optBoolean(it) }?.toList() ?: emptyList()

                        SectionCard(
                            icon = Icons.Filled.Layers,
                            badgeColor = HyperBlue,
                            title = strings.text(R.string.workbench_module_sets)
                        ) {
                            if (pendingSet != null) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(
                                        text = "${pendingSet.optString("profile_id")} (reboot)",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.primary,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                    TextButton(
                                        enabled = !busy,
                                        onClick = { runAction { workbenchCommand(strings, "set-cancel"); null } }
                                    ) { Text(strings.text(R.string.workbench_cancel)) }
                                }
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                OutlinedTextField(
                                    value = newSetName,
                                    onValueChange = { newSetName = it },
                                    placeholder = { Text(strings.text(R.string.workbench_games)) },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f)
                                )
                                FilledTonalButton(
                                    enabled = !busy,
                                    onClick = {
                                        val label = newSetName.trim().ifBlank { "preset-${profiles.size + 1}" }
                                        val safeId = label.lowercase().replace(Regex("[^a-z0-9_-]"), "-").trim('-').ifBlank { "set-${System.currentTimeMillis() % 10000}" }.take(28)
                                        val payload = JSONObject()
                                            .put("id", safeId)
                                            .put("name", label)
                                            .put("enabled", JSONArray(activeIds))
                                        runAction(refreshHistory = true) {
                                            workbenchCommand(strings, "set-save", payload.toString())
                                            newSetName = ""
                                            strings.text(R.string.workbench_set_saved)
                                        }
                                    }
                                ) { Text(strings.text(R.string.workbench_save_set)) }
                            }

                            profiles.forEach { p ->
                                val pid = p.optString("id")
                                val pname = p.optString("name").ifBlank { pid }
                                val pcount = p.optJSONArray("enabled")?.length() ?: 0
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text("$pname ($pcount)", style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        TextButton(
                                            enabled = !busy && bootDaemonReady,
                                            onClick = {
                                                runAction(refreshHistory = true) {
                                                    workbenchCommand(strings, "set-queue ${wbQuote(pid)}")
                                                    strings.text(R.string.workbench_done_the_set_will_activate_on_the)
                                                }
                                            }
                                        ) { Text(strings.text(R.string.workbench_apply_on_next_boot)) }

                                        IconButton(
                                            enabled = !busy,
                                            onClick = {
                                                runAction {
                                                    workbenchCommand(strings, "set-delete ${wbQuote(pid)}")
                                                    null
                                                }
                                            }
                                        ) {
                                            Icon(Icons.Filled.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ==================== TAB 3: HISTORY (ZERO JITTER) ====================
                    3 -> {
                        FlightRecorderPanel()

                        val sessions = ledger?.optJSONArray("sessions").objects()
                        val events = ledger?.optJSONArray("events").objects()

                        SectionCard(
                            icon = Icons.Filled.ReceiptLong,
                            badgeColor = HyperEmerald,
                            title = strings.text(R.string.workbench_history),
                            subtitle = "${events.size + sessions.size}"
                        ) {
                            if (sessions.isEmpty() && events.isEmpty()) {
                                Text(
                                    text = if (ledgerRefreshing) "..." else strings.text(R.string.workbench_no_recorded_operations_yet),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }

                            sessions.take(15).forEach { s ->
                                val sid = s.optString("id")
                                val undone = !s.isNull("undone_at_ms") && s.optLong("undone_at_ms") > 0
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            text = "${s.optString("scope")} · ${s.optString("state")}",
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium
                                        )
                                        Text(
                                            text = shortTime(strings.locale, s.optLong("started_ms")),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                    }
                                    if (!undone && s.optBoolean("can_undo", false)) {
                                        TextButton(
                                            enabled = !busy,
                                            onClick = {
                                                runAction(refreshHistory = true) {
                                                    workbenchCommand(strings, "undo-apply ${wbQuote(sid)}")
                                                    strings.text(R.string.workbench_changes_reverted)
                                                }
                                            }
                                        ) { Text(strings.text(R.string.workbench_undo)) }
                                    }
                                }
                                HorizontalDivider(thickness = 0.5.dp)
                            }

                            events.take(25).forEach { ev ->
                                val kind = ev.optString("kind").replace('_', ' ')
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(
                                        text = kind,
                                        style = MaterialTheme.typography.bodySmall,
                                        fontWeight = FontWeight.Medium,
                                        modifier = Modifier.weight(1f)
                                    )
                                    Text(
                                        text = shortTime(strings.locale, ev.optLong("unix_ms")),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showAppPicker) {
        val filtered = remember(candidateApps, appSearch) {
            val q = appSearch.trim().lowercase()
            if (q.isEmpty()) candidateApps
            else candidateApps.filter { it.optString("package").lowercase().contains(q) }
        }
        AlertDialog(
            onDismissRequest = { showAppPicker = false },
            title = { Text("One-shot Root") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = appSearch,
                        onValueChange = { appSearch = it },
                        placeholder = { Text("package...") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Column(
                        modifier = Modifier.heightIn(max = 340.dp).verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        filtered.take(80).forEach { app ->
                            val pkg = app.optString("package")
                            val uid = app.optInt("uid")
                            val hasRoot = app.optBoolean("has_root", false)
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = MaterialTheme.colorScheme.surfaceContainerLow,
                                modifier = Modifier.fillMaxWidth().clickable {
                                    showAppPicker = false
                                    val payload = JSONObject()
                                        .put("uid", uid)
                                        .put("package", pkg)
                                        .put("ttl_secs", oneshotTtl)
                                    runAction(refreshHistory = true) {
                                        workbenchCommand(strings, "oneshot-grant", payload.toString())
                                        "$pkg · 1x root (${oneshotTtl / 60}m)"
                                    }
                                }
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(pkg, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.Medium)
                                        Text("UID $uid", style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                    if (hasRoot) {
                                        StatusPill("SU", HyperEmerald)
                                    }
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showAppPicker = false }) {
                    Text(strings.text(R.string.workbench_close))
                }
            }
        )
    }
}
