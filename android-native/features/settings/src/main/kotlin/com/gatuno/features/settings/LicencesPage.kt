package com.gatuno.features.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.templates.SubPageBar
import com.gatuno.featureapi.PanePlacement
import com.gatuno.features.settings.components.organisms.LicenceList
import com.gatuno.features.settings.components.organisms.LicenceText
import com.gatuno.features.settings.components.templates.LicencePage

/** The open-source licences of the about page: the list, and the text of the one that was tapped. */
@Composable
internal fun LicencesPage(
    source: LicenceSource,
    pane: PanePlacement,
    onBack: () -> Unit,
) {
    val licences by produceState<Licences?>(null, source) { value = source.read() }
    var opened by rememberSaveable { mutableStateOf<Int?>(null) }
    val places = rememberSaveableStateHolder()
    // The list is a few milliseconds away: the page is empty until then, without an indicator that flashes.
    val read = licences
    // Keeps where the list was scrolled to while a text is open.
    places.SaveableStateProvider(opened ?: LIST) {
        val licence = opened?.let { read?.entries?.getOrNull(it) }
        if (opened == null) {
            LicencePage(bar(R.string.settings_licences_bar, onBack), pane) {
                if (read != null) LicenceList(read, onOpen = { opened = read.entries.indexOf(it) })
            }
        } else {
            LicencePage(bar(R.string.settings_licence_title) { opened = null }, pane) {
                if (licence != null) LicenceText(licence)
            }
        }
    }
}

private const val LIST = -1

/** In a pane the page draws its own heading, beside the arrow. */
@Composable
private fun bar(
    title: Int,
    onBack: () -> Unit,
) = SubPageBar(stringResource(title), paneHeading = null, onBack)
