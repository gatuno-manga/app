package com.gatuno.features.settings.components.molecules

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.AppVersion
import com.gatuno.features.settings.R
import com.gatuno.designsystem.R as DesignR

private val LogoSize = 56.dp

/** The name of the app, which is the same in every language. */
private const val APP_NAME = "Gatuno"

/** The logo, the name and the [version] of the app. A screen reader stops at them once. */
@Composable
internal fun AppIdentity(
    version: AppVersion,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Image(painterResource(DesignR.drawable.gatuno_logo), contentDescription = null, Modifier.size(LogoSize))
        Text(
            APP_NAME,
            Modifier.fillMaxWidth(),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.headlineSmall,
        )
        Text(
            text = stringResource(R.string.settings_about_version, version.name, version.number),
            modifier = Modifier.fillMaxWidth(),
            color = LocalGatunoColors.current.textSecondary,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
