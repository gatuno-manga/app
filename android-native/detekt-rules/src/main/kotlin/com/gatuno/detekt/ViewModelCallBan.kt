package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtConstantExpression
import org.jetbrains.kotlin.psi.KtLambdaExpression
import org.jetbrains.kotlin.psi.KtQualifiedExpression

/**
 * Base of the orchestration bans (#331 decision 3): Rust owns timing, retries
 * and polling, so a ViewModel must not schedule any of it. Each subclass names
 * the calls it forbids; test sources and code outside a `*ViewModel` are exempt.
 */
abstract class ViewModelCallBan(
    config: Config,
    id: String,
    description: String,
) : DesignSystemRule(config, id, description) {
    /** True when [call], already known to sit in a ViewModel, is the banned one. */
    protected abstract fun isBanned(call: KtCallExpression): Boolean

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.isInViewModel() && !expression.isInTestSource() && isBanned(expression)) {
            flag(expression, "${expression.calleeExpression?.text} is orchestration; Rust owns it (#331 decision 3).")
        }
    }

    protected fun KtCallExpression.name(): String? = calleeExpression?.text

    /** `a.b()` is qualified, a bare `b()` is not. */
    protected fun KtCallExpression.isQualified(): Boolean = (parent as? KtQualifiedExpression)?.selectorExpression == this
}

/** `delay(...)` in a ViewModel. */
class NoDelayInViewModel(config: Config = Config.empty) :
    ViewModelCallBan(config, "NoDelayInViewModel", "A ViewModel calls delay.") {
    override fun isBanned(call: KtCallExpression) = call.name() == "delay"
}

/** `withTimeout` and `withTimeoutOrNull` in a ViewModel. */
class NoTimeoutInViewModel(config: Config = Config.empty) :
    ViewModelCallBan(config, "NoTimeoutInViewModel", "A ViewModel sets a timeout.") {
    override fun isBanned(call: KtCallExpression) = call.name() in setOf("withTimeout", "withTimeoutOrNull")
}

/**
 * `retry` and `retryWhen` in a ViewModel. A qualified call with no lambda and no
 * number argument (`core.downloads.retry(id)`) forwards a user action to Rust
 * and stays legal; `flow.retry(3)`, `retryWhen { }` and a bare `retry { }` are
 * flagged. `flow.retry()` with no arguments (retries forever) is a known miss.
 */
class NoRetryInViewModel(config: Config = Config.empty) :
    ViewModelCallBan(config, "NoRetryInViewModel", "A ViewModel retries work itself.") {
    override fun isBanned(call: KtCallExpression): Boolean {
        if (call.name() !in setOf("retry", "retryWhen")) return false
        val forwards = call.isQualified() && call.lambdaArguments.isEmpty() && call.valueArguments.none { it.isLambdaOrNumber() }
        return !forwards
    }

    private fun org.jetbrains.kotlin.psi.KtValueArgument.isLambdaOrNumber(): Boolean {
        val argument = getArgumentExpression()
        return argument is KtLambdaExpression || (argument is KtConstantExpression && argument.text.firstOrNull()?.isDigit() == true)
    }
}

/**
 * Timers in a ViewModel: the `Timer` and `CountDownTimer` constructors, the
 * bare `timer` / `fixedRateTimer` helpers (a qualified `x.timer()` is somebody
 * else's function) and Handler's `postDelayed` / `postAtTime`.
 */
class NoTimerInViewModel(config: Config = Config.empty) :
    ViewModelCallBan(config, "NoTimerInViewModel", "A ViewModel runs a timer.") {
    override fun isBanned(call: KtCallExpression): Boolean =
        when (call.name()) {
            "Timer", "CountDownTimer", "postDelayed", "postAtTime" -> true
            "timer", "fixedRateTimer" -> !call.isQualified()
            else -> false
        }
}
