package fixtures

import android.os.CountDownTimer
import android.os.Handler
import java.util.Timer

class TimerViewModel(private val handler: Handler) {
    fun start() {
        Timer()
        object : CountDownTimer(1000, 100) {}
        CountDownTimer(1000, 100)
        handler.postDelayed({ }, 1000)
    }
}
