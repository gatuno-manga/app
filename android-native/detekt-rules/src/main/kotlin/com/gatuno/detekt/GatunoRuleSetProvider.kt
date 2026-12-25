package com.gatuno.detekt

import io.gitlab.arturbosch.detekt.api.Config
import io.gitlab.arturbosch.detekt.api.RuleSet
import io.gitlab.arturbosch.detekt.api.RuleSetProvider

/** Gatuno's own detekt rules, for the gaps stock detekt and compose-rules leave. */
class GatunoRuleSetProvider : RuleSetProvider {
    override val ruleSetId: String = "gatuno"

    override fun instance(config: Config): RuleSet =
        RuleSet(
            ruleSetId,
            listOf(
                ComposableParameterCount(config),
                HardcodedColor(config),
                InlineTextStyle(config),
                InvisibleVectorInk(config),
                MissingClickSemantics(config),
                NoBlockingOnCoreAccessor(config),
                NoDelayInViewModel(config),
                NoGeneratedObjectConstruction(config),
                NoInfiniteLoopInViewModel(config),
                NoMutableDomainStateInViewModel(config),
                NoRetryInViewModel(config),
                NoTimeoutInViewModel(config),
                NoTimerInViewModel(config),
                NoBooleanParameter(config),
                RawMaterialWidgetOutsideAtoms(config),
                SmallTapTarget(config),
                ViewModelBaseClass(config),
            ),
        )
}
