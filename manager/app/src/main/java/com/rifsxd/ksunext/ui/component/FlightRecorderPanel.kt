package com.rifsxd.ksunext.ui.component

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.rifsxd.ksunext.R
import com.rifsxd.ksunext.ksuApp
import com.rifsxd.ksunext.ui.theme.StyleCard
import com.rifsxd.ksunext.ui.util.WorkbenchStrings
import com.rifsxd.ksunext.ui.util.rememberWorkbenchStrings
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.coroutines.resume
import org.json.JSONObject
import java.text.DateFormat
import java.util.Date

private fun parseJsonLine(raw: String): JSONObject {
    val start = raw.indexOf('{')
    val end = raw.lastIndexOf('}')
    check(start >= 0 && end >= start) { raw.take(240).ifBlank { "Empty daemon response" } }
    return JSONObject(raw.substring(start, end + 1))
}

private fun recorderEvent(strings: WorkbenchStrings, event: JSONObject): String {
    val data = event.optJSONObject("data") ?: JSONObject()
    val module = data.optString("module_id").takeUnless { it.isBlank() || it == "null" }
        ?: strings.text(R.string.flight_recorder_general_script)
    val clock = DateFormat.getTimeInstance(DateFormat.SHORT, strings.locale)
        .format(Date(event.optLong("unix_ms")))
    val description = when (event.optString("kind")) {
        "recorder_toggled" -> strings.text(R.string.flight_recorder_toggled_on)
        "bootloop_quarantine" -> "Bootloop Protect: ${data.optString("reason")}"
        "script_spawned", "script_spawned_deadline", "script_spawned_async" ->
            strings.text(R.string.flight_recorder_script_started, module, "")
        "script_exit" -> strings.text(R.string.flight_recorder_script_exited, module, data.optString("status"))
        "script_launch_or_wait_error" ->
            strings.text(R.string.flight_recorder_launch_or_wait_error, module, data.optString("status"))
        "script_wait_timeout" ->
            strings.text(R.string.flight_recorder_timed_out_this_does_not_confirm_that_the, module)
        "stage_error" -> strings.text(R.string.flight_recorder_stage_error, data.optString("stage"), data.optString("error"))
        "stage_observation" -> "${data.optString("stage")} (+${data.optJSONArray("mounts_added")?.length() ?: 0} mnt)"
        "workbench_event" -> {
            val details = data.optJSONObject("data")
            when (val k = data.optString("kind")) {
                "kernel_root_event" -> {
                    val pkgs = details?.optJSONArray("packages_for_uid")
                    val who = if (pkgs != null && pkgs.length() > 0) pkgs.optString(0)
                    else "UID ${details?.optInt("uid", -1)}"
                    strings.text(R.string.flight_recorder_root_event, who, details?.optInt("pid", 0) ?: 0)
                }
                else -> k.replace('_', ' ')
            }
        }
        else -> event.optString("kind")
    }
    return "$clock · $description"
}

private fun recorderEvents(value: JSONObject): List<JSONObject> {
    val array = value.optJSONArray("events") ?: return emptyList()
    return (0 until array.length()).mapNotNull { array.optJSONObject(it) }.asReversed()
}

@Composable
fun FlightRecorderPanel() {
    val strings = rememberWorkbenchStrings()
    val scope = rememberCoroutineScope()
    var enabled by remember { mutableStateOf(false) }
    var available by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var report by remember { mutableStateOf<JSONObject?>(null) }
    var count by remember { mutableIntStateOf(0) }
    var error by remember { mutableStateOf<String?>(null) }
    var exportText by remember { mutableStateOf("") }

    val exporter = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri != null) scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    checkNotNull(ksuApp.contentResolver.openOutputStream(uri)).bufferedWriter().use { it.write(exportText) }
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { error = strings.text(R.string.workbench_failed_to_save_report) }
        }
    }

    suspend fun runRecorderCmd(subcmd: String): Shell.Result =
        withTimeout(8_000L) {
            suspendCancellableCoroutine { cont ->
                val daemon = "'" + (ksuApp.applicationInfo.nativeLibraryDir + "/liblsud.so").replace("'", "'\\''") + "'"
                val out = ArrayList<String>()
                val err = ArrayList<String>()
                Shell.cmd("$daemon flight-recorder $subcmd </dev/null").to(out, err).submit { res ->
                    if (cont.isActive) cont.resume(res)
                }
            }
        }

    suspend fun refresh(show: Boolean) {
        busy = true
        try {
            val result = runRecorderCmd("report")
            check(result.isSuccess) {
                result.err.joinToString("\n").ifBlank { strings.text(R.string.flight_recorder_log_unavailable) }
            }
            val raw = result.out.joinToString("\n")
            val json = parseJsonLine(raw)
            enabled = json.optBoolean("enabled", false)
            count = json.optJSONArray("events")?.length() ?: 0
            available = true
            error = null
            if (show) report = json
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) {
            available = false
            error = e.message ?: strings.text(R.string.flight_recorder_failed_to_read_log)
        } finally {
            busy = false
        }
    }

    LaunchedEffect(Unit) { refresh(false) }

    StyleCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(horizontal = 18.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(Modifier.weight(1f)) {
                    Text(
                        text = "Flight Recorder",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = if (!available) strings.text(R.string.flight_recorder_log_unavailable)
                        else "${if (enabled) strings.text(R.string.flight_recorder_recording_enabled) else strings.text(R.string.flight_recorder_recording_disabled)} · $count",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Switch(
                    checked = enabled,
                    enabled = available && !busy,
                    onCheckedChange = { checked ->
                        scope.launch {
                            busy = true
                            try {
                                runRecorderCmd(if (checked) "enable" else "disable")
                                refresh(false)
                            } catch (e: CancellationException) { throw e }
                            catch (e: Exception) { error = e.message }
                            finally { busy = false }
                        }
                    }
                )
            }
            error?.let {
                Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            }
            if (available && count > 0) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(
                        enabled = !busy,
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        onClick = { scope.launch { refresh(true) } }
                    ) {
                        Text(strings.text(R.string.flight_recorder_what_happened))
                    }
                    TextButton(
                        enabled = !busy,
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        onClick = {
                            scope.launch {
                                busy = true
                                try {
                                    runRecorderCmd("clear")
                                    refresh(false)
                                } catch (e: CancellationException) { throw e }
                                catch (e: Exception) { error = e.message }
                                finally { busy = false }
                            }
                        }
                    ) {
                        Text(strings.text(R.string.flight_recorder_clear))
                    }
                }
            }
        }
    }

    report?.let { value ->
        val events = recorderEvents(value)
        AlertDialog(
            onDismissRequest = { report = null },
            title = { Text("Flight Recorder (${events.size})") },
            text = {
                Column(
                    Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (events.isEmpty()) {
                        Text(strings.text(R.string.flight_recorder_recording_disabled))
                    }
                    events.take(50).forEach { ev ->
                        SelectionContainer {
                            Text(recorderEvent(strings, ev), style = MaterialTheme.typography.bodySmall)
                        }
                        HorizontalDivider(thickness = 0.5.dp)
                    }
                }
            },
            dismissButton = {
                if (events.isNotEmpty()) {
                    TextButton(onClick = {
                        exportText = events.joinToString("\n") { recorderEvent(strings, it) }
                        exporter.launch("LiptonSU-FlightRecorder.txt")
                    }) { Text(strings.text(R.string.workbench_save_report)) }
                }
            },
            confirmButton = {
                TextButton(onClick = { report = null }) { Text(strings.text(R.string.workbench_close)) }
            }
        )
    }
}
