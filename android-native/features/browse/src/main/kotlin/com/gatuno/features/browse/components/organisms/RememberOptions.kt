package com.gatuno.features.browse.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.features.browse.OptionIndex
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** From how many options on their index is made off the main thread. */
private const val LONG_LIST = 200

/** The options of a list, in the order they had when the sheet opened; null while they are prepared. */
@Composable
internal fun rememberOptions(
    options: BrowseFilterOptions,
    chosen: () -> List<String>,
): OptionIndex? {
    val first = remember { chosen().toSet() }
    val ready = remember(options) { if (isLong(options)) null else OptionIndex(options, first) }
    val made by produceState<Pair<BrowseFilterOptions, OptionIndex>?>(null, options) {
        if (isLong(options)) value = options to withContext(Dispatchers.Default) { OptionIndex(options, first) }
    }
    return ready ?: made?.takeIf { it.first == options }?.second
}

/** Whether to make the index of [options] would hold the main thread. */
private fun isLong(options: BrowseFilterOptions): Boolean =
    options is BrowseFilterOptions.Ready && options.options.size > LONG_LIST
