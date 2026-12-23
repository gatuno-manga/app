package fixtures

import com.gatuno.core.ffi.Core
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel

class CounterViewModel(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
) : ScreenViewModel<HomeRoute>(core, inputs)
