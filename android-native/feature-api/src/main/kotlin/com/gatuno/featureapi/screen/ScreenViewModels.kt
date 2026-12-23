package com.gatuno.featureapi.screen

import androidx.compose.runtime.Composable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.gatuno.core.ffi.Core
import com.gatuno.featureapi.route.Route

/**
 * The ViewModel of the screen being composed (#587). Its owner is the back-stack entry the
 * screen is drawn in, so two entries of one destination have two ViewModels, a configuration
 * change keeps the one of each entry, and removing an entry clears its ViewModel.
 *
 * [create] is the constructor of the ViewModel, `::BookDetailsViewModel`: it runs once per
 * entry, with [core] and the inputs read from the saved state of the entry.
 */
@Composable
inline fun <reified R : Route, reified VM : ViewModel> screenViewModel(
    core: Core,
    crossinline create: (Core, ScreenInputs<R>) -> VM,
): VM =
    viewModel(
        factory = viewModelFactory { initializer { create(core, createSavedStateHandle().screenInputs<R>()) } },
    )
