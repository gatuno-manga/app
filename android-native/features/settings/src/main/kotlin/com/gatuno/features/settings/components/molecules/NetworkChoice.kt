package com.gatuno.features.settings.components.molecules

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.DownloadNetwork
import com.gatuno.core.ffi.DownloadRule
import com.gatuno.core.ffi.DownloadRuleType
import com.gatuno.designsystem.components.atoms.TextSegment
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.R

private const val DISABLED_ALPHA = 0.38f

/**
 * The network of one book type (`App/Molecule/Configurações/Linha de tipo`): its name, with a hint
 * for what the name leaves out, above the two networks. A screen reader finds one radio group that
 * carries the name and the hint, so the texts are not read a second time.
 */
@Composable
internal fun NetworkChoice(
    rule: DownloadRule,
    label: String,
    enabled: Boolean,
    onChoose: (DownloadNetwork) -> Unit,
    modifier: Modifier = Modifier,
) {
    val hint =
        if (rule.bookType == DownloadRuleType.OTHER) {
            stringResource(R.string.settings_settings_download_other_hint)
        } else {
            null
        }
    Column(
        modifier =
            modifier
                .selectableGroup()
                .semantics { contentDescription = listOfNotNull(label, hint).joinToString() }
                .alpha(if (enabled) 1f else DISABLED_ALPHA),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Caption(label, hint)
        Segments(rule.network, enabled, onChoose)
    }
}

@Composable
private fun Caption(
    label: String,
    hint: String?,
) {
    Column(Modifier.clearAndSetSemantics {}) {
        Text(label, style = MaterialTheme.typography.labelMedium)
        if (hint != null) {
            Text(
                text = hint,
                style = MaterialTheme.typography.labelSmall,
                color = LocalGatunoColors.current.textSecondary,
            )
        }
    }
}

/** The two networks, as high as the higher one: with a large font a name takes two lines. */
@Composable
private fun Segments(
    current: DownloadNetwork,
    enabled: Boolean,
    onChoose: (DownloadNetwork) -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val outline = MaterialTheme.colorScheme.outline
    Row(
        modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .clip(shape)
            .border(1.dp, outline, shape),
    ) {
        DownloadNetwork.entries.forEachIndexed { index, network ->
            if (index > 0) VerticalDivider(color = outline)
            TextSegment(
                text = stringResource(network.label()),
                chosen = network == current,
                onChoose = { onChoose(network) },
                modifier = Modifier.weight(1f).fillMaxHeight(),
                enabled = enabled,
            )
        }
    }
}

private fun DownloadNetwork.label(): Int =
    when (this) {
        DownloadNetwork.WIFI_ONLY -> R.string.settings_settings_download_wifi_only
        DownloadNetwork.WIFI_AND_MOBILE -> R.string.settings_settings_download_wifi_and_mobile
    }
