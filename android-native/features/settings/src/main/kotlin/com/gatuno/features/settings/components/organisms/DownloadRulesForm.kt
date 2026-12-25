package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.DownloadNetwork
import com.gatuno.core.ffi.DownloadRuleType
import com.gatuno.core.ffi.DownloadRulesPhase
import com.gatuno.core.ffi.DownloadRulesState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.settings.R
import com.gatuno.features.settings.components.molecules.NetworkChoice
import com.gatuno.features.settings.components.molecules.SettingsNote
import com.gatuno.designsystem.R as DesignR

/**
 * The rule of each book type under [heading], and what a change of a rule does (`DOWN-A2`). The
 * controls are disabled until the saved rules are known. [heading] is null where the page has it.
 */
@Composable
internal fun DownloadRulesForm(
    state: DownloadRulesState,
    heading: String?,
    onChoose: (DownloadRuleType, DownloadNetwork) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l)) {
        if (heading != null) {
            Text(heading, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        }
        state.rules.forEach { rule ->
            NetworkChoice(
                rule = rule,
                label = stringResource(rule.bookType.label()),
                enabled = state.phase == DownloadRulesPhase.READY,
                onChoose = { network -> onChoose(rule.bookType, network) },
            )
        }
        SettingsNote(stringResource(R.string.settings_settings_download_network_notice))
    }
}

private fun DownloadRuleType.label(): Int =
    when (this) {
        DownloadRuleType.MANGA -> DesignR.string.book_type_manga
        DownloadRuleType.MANHWA -> DesignR.string.book_type_manhwa
        DownloadRuleType.MANHUA -> DesignR.string.book_type_manhua
        DownloadRuleType.BOOK -> DesignR.string.book_type_book
        DownloadRuleType.OTHER -> DesignR.string.book_type_other
    }
