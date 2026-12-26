package com.gatuno.features.settings.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.settings.Licence
import com.gatuno.features.settings.components.molecules.LicenceTerms
import com.gatuno.features.settings.components.templates.LazySubPageColumn

/** The whole licence, a paragraph at a time: a text can be 15 000 characters, and a screen reader stops at each. */
@Composable
internal fun LicenceText(
    licence: Licence,
    modifier: Modifier = Modifier,
) {
    val paragraphs = remember(licence) { licence.texts.flatMap { it.split("\n\n") } }
    LazySubPageColumn(modifier) {
        item { LicenceHeader(licence) }
        items(paragraphs) { paragraph ->
            Text(
                text = paragraph,
                modifier = Modifier.padding(top = GatunoSpacing.md),
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
private fun LicenceHeader(licence: Licence) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Text(licence.name, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        LicenceTerms(licence)
        if (licence.source.isNotEmpty()) {
            Text(
                text = licence.source,
                color = LocalGatunoColors.current.textSecondary,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}
