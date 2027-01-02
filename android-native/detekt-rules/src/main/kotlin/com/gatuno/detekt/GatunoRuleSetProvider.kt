package com.gatuno.detekt

import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider

/** Gatuno's own detekt rules, for the gaps stock detekt and compose-rules leave. */
class GatunoRuleSetProvider : RuleSetProvider {
    override val ruleSetId: RuleSetId = RuleSetId("gatuno")

    override fun instance(): RuleSet =
        RuleSet(
            ruleSetId,
            listOf(
                ::ComposableParameterCount,
                ::HardcodedColor,
                ::InlineTextStyle,
                ::InvisibleVectorInk,
                ::MissingClickSemantics,
                ::NoBlockingOnCoreAccessor,
                ::NoDelayInViewModel,
                ::NoGeneratedObjectConstruction,
                ::NoInfiniteLoopInViewModel,
                ::NoMutableDomainStateInViewModel,
                ::NoRetryInViewModel,
                ::NoTimeoutInViewModel,
                ::NoTimerInViewModel,
                ::NoBooleanParameter,
                ::RawMaterialWidgetOutsideAtoms,
                ::SmallTapTarget,
                ::ViewModelBaseClass,
            ),
        )
}
