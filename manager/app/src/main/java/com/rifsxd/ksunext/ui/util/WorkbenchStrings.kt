package com.rifsxd.ksunext.ui.util

import android.content.Context
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import com.rifsxd.ksunext.R
import java.util.Locale

/** Uses the Activity's locale-aware context, including pre-Android-13 overrides. */
internal class WorkbenchStrings(private val context: Context) {
    val locale: Locale get() = context.resources.configuration.locales[0]

    fun text(@StringRes resource: Int, vararg arguments: Any?): String =
        if (arguments.isEmpty()) context.getString(resource)
        else context.getString(resource, *arguments)

    fun state(code: String?): String = when (code) {
        "completed" -> text(R.string.workbench_completed)
        "failed" -> text(R.string.workbench_not_completed)
        "started" -> text(R.string.workbench_no_completion_confirmation)
        "observation_failed" -> text(R.string.workbench_failed_to_check_result)
        "confirmed" -> text(R.string.workbench_configuration_accepted)
        "rolled_back" -> text(R.string.workbench_previous_configuration_restored)
        "queued" -> text(R.string.workbench_switchover_scheduled)
        "activated" -> text(R.string.workbench_the_module_set_is_being_checked_during_boot)
        "already_active" -> text(R.string.workbench_the_module_set_is_being_checked_during_boot)
        else -> code.orEmpty()
    }
}

@Composable
internal fun rememberWorkbenchStrings(): WorkbenchStrings {
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    return remember(context, configuration) { WorkbenchStrings(context) }
}
