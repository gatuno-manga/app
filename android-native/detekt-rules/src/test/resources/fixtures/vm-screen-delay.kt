package fixtures

import com.gatuno.core.ffi.Core
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.delay

class CounterScreen(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
) : ScreenViewModel<HomeRoute>(core, inputs) {
    suspend fun poll() {
        run { delay(1000) }
    }
}
