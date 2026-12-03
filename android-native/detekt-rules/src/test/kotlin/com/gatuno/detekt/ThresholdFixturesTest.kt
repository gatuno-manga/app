package com.gatuno.detekt

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.CsvSource

/**
 * One fixture per side of each limit: the at-limit file is clean for the rule,
 * the one-over file trips exactly that rule. Both sides together catch an
 * off-by-one in `config/detekt/detekt.yml`.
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
    )
    fun `fixture trips only the expected rule`(
        fixture: String,
        expected: String?,
    ) {
        val fired = FixtureLinter.ruleIds(fixture)
        val rules = LIMIT_RULES + COMPOSE_PROBE
        assertEquals(setOfNotNull(expected?.ifBlank { null }), fired.filter { it in rules }.toSet())
    }

    private companion object {
        val LIMIT_RULES =
            setOf("LongParameterList", "LongMethod", "NestedBlockDepth", "ComposableParameterCount", "NoBooleanParameter")
        val COMPOSE_PROBE = setOf("ModifierMissing")
    }
}
