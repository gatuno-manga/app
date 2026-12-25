package com.gatuno.detekt

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.CsvSource
import java.nio.file.Paths

/**
 * Each limit has an at-limit fixture, clean for the rule, and a one-over fixture
 * that trips exactly that rule; both sides together catch an off-by-one in
 * `config/detekt/detekt.yml`. Each design-system rule has a violation fixture
 * plus one fixture per exemption (theme or atoms package, test source, a
 * compliant call), and each must stay clean. The ViewModel bans (#353) follow the
 * same shape: one violation fixture per ban, plus a clean one per exemption. The
 * ban on blocking on the `Core` accessor (#564) has one fixture per pattern (the
 * call, the call under an alias, the pair of imports) and three clean ones. The
 * one ViewModel supertype of a feature (#587) has a fixture per way of naming
 * `ViewModel` or `AndroidViewModel`, and three clean ones.
 */
class ThresholdFixturesTest {
    @ParameterizedTest(name = "{0} -> {1}")
    @CsvSource(
        "params-function-at-limit,",
        "params-function-over-limit,LongParameterList",
        "params-constructor-at-limit,",
        "params-constructor-over-limit,LongParameterList",
        "params-data-class-exempt,",
        "method-at-limit,",
        "method-over-limit,LongMethod",
        "nesting-at-limit,",
        "nesting-over-limit,NestedBlockDepth",
        "composable-at-limit,",
        "composable-over-limit,ComposableParameterCount",
        "boolean-param,NoBooleanParameter",
        "boolean-param-nullable,NoBooleanParameter",
        "boolean-param-qualified,NoBooleanParameter",
        "boolean-exempt,",
        "compose-modifier-missing,ModifierMissing",
        "hardcoded-color,HardcodedColor",
        "hardcoded-color-hsv,HardcodedColor",
        "hardcoded-color-clean,",
        "hardcoded-color-theme,",
        "src/test/kotlin/hardcoded-color-test-source,",
        "inline-text-style,InlineTextStyle",
        "inline-text-style-clean,",
        "inline-text-style-theme,",
        "src/test/kotlin/inline-text-style-test-source,",
        "vector-ink,InvisibleVectorInk",
        "vector-ink-transparent,InvisibleVectorInk",
        "vector-ink-fq,InvisibleVectorInk",
        "vector-ink-alias,InvisibleVectorInk",
        "vector-ink-member,InvisibleVectorInk",
        "vector-ink-property,InvisibleVectorInk",
        "vector-ink-clean,",
        "src/test/kotlin/vector-ink-test-source,",
        "raw-widget,RawMaterialWidgetOutsideAtoms",
        "raw-widget-toggle,RawMaterialWidgetOutsideAtoms",
        "raw-widget-atoms,",
        "raw-widget-clean,",
        "click-semantics,MissingClickSemantics",
        "click-semantics-label,",
        "click-semantics-role,",
        "click-semantics-chain,",
        "click-semantics-atoms,",
        "tap-target-small,SmallTapTarget",
        "tap-target-small-min,SmallTapTarget",
        "tap-target-at-limit,",
        "tap-target-minimum,",
        "tap-target-not-clickable,",
        "vm-delay,NoDelayInViewModel",
        "vm-timeout,NoTimeoutInViewModel",
        "vm-retry,NoRetryInViewModel",
        "vm-timer,NoTimerInViewModel",
        "vm-infinite-loop,NoInfiniteLoopInViewModel",
        "vm-infinite-do-while,NoInfiniteLoopInViewModel",
        "vm-companion-nested,NoDelayInViewModel",
        "vm-mutable-domain,NoMutableDomainStateInViewModel",
        "vm-mutable-domain-nested,NoMutableDomainStateInViewModel",
        "vm-mutable-domain-fq,NoMutableDomainStateInViewModel",
        "vm-mutable-domain-alias,NoMutableDomainStateInViewModel",
        "vm-screen-delay,NoDelayInViewModel",
        "vm-clean-not-viewmodel,",
        "vm-clean-retry-forward,",
        "vm-clean-timer-lookalike,",
        "vm-clean-ui-state,",
        "vm-clean-prefix,",
        "vm-clean-star-import,",
        "vm-clean-local,",
        "vm-clean-immutable,",
        "src/test/kotlin/vm-test-source,",
        "ds-theme-color,",
        "ds-atoms-button,",
        "ds-molecules-color,HardcodedColor",
        "ds-molecules-button,RawMaterialWidgetOutsideAtoms",
        "generated-nohandle-import,NoGeneratedObjectConstruction",
        "generated-nohandle-fq,NoGeneratedObjectConstruction",
        "generated-core-call,NoGeneratedObjectConstruction",
        "generated-core-alias,NoGeneratedObjectConstruction",
        "generated-core-fq,NoGeneratedObjectConstruction",
        "generated-star-import,NoGeneratedObjectConstruction",
        "generated-clean,",
        "android-native/testing/generated-fake,",
        // The path `detekt.yml` names as the one file that may call `Core(...)` (#564).
        "android-native/core/src/main/kotlin/com/gatuno/core/start/CoreAccessor,",
        "blocking-accessor-call,NoBlockingOnCoreAccessor",
        "blocking-accessor-alias,NoBlockingOnCoreAccessor",
        "blocking-accessor-imports,NoBlockingOnCoreAccessor",
        "blocking-accessor-member,NoBlockingOnCoreAccessor",
        "blocking-accessor-star-coroutines,NoBlockingOnCoreAccessor",
        "blocking-accessor-star-start,NoBlockingOnCoreAccessor",
        "blocking-star-coroutines-clean,",
        "blocking-accessor-clean,",
        "blocking-other-clean,",
        "src/test/kotlin/blocking-accessor-test-source,",
        "android-native/features/sample/viewmodel-import,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-android,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-alias,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-star,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-fq,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-object,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-typealias,ViewModelBaseClass",
        // A feature's tests are covered too: a ViewModel of a test extends the base class as well.
        "android-native/features/sample/src/test/kotlin/viewmodel-test-source,ViewModelBaseClass",
        "android-native/features/sample/viewmodel-screen-clean,",
        "android-native/features/sample/viewmodel-other-package-clean,",
        // Outside a feature module the rule does not apply: `:feature-api` declares the base class.
        "viewmodel-outside-features-clean,",
    )
    fun `fixture trips only the expected rule`(
        fixture: String,
        expected: String?,
    ) {
        val fired = FixtureLinter.ruleIds(fixture)
        val rules = LIMIT_RULES + GATUNO_RULES + COMPOSE_PROBE
        assertEquals(setOfNotNull(expected?.ifBlank { null }), fired.filter { it in rules }.toSet())
    }

    @Test
    fun `Core construction is allowed in the file the rule configuration names`() {
        val config = Paths.get(System.getProperty("gatuno.detekt.fixtures")).resolve("../config/allowed-core-file.yml").normalize()
        assertEquals(emptySet<String>(), FixtureLinter.ruleIds("generated-core-allowed", config))
        assertEquals(setOf("NoGeneratedObjectConstruction"), FixtureLinter.ruleIds("generated-core-call", config))
    }

    private companion object {
        val LIMIT_RULES =
            setOf("LongParameterList", "LongMethod", "NestedBlockDepth", "ComposableParameterCount", "NoBooleanParameter")
        val GATUNO_RULES =
            setOf(
                "HardcodedColor", "InlineTextStyle", "InvisibleVectorInk", "RawMaterialWidgetOutsideAtoms",
                "MissingClickSemantics", "SmallTapTarget", "NoGeneratedObjectConstruction", "NoBlockingOnCoreAccessor", "NoDelayInViewModel", "NoTimeoutInViewModel",
                "NoRetryInViewModel", "NoTimerInViewModel", "NoInfiniteLoopInViewModel", "NoMutableDomainStateInViewModel", "ViewModelBaseClass",
            )
        val COMPOSE_PROBE = setOf("ModifierMissing")
    }
}
