package com.gatuno.features.authentication

/**
 * A password as typed. It lives in the memory of the ViewModel only: a rotation keeps it, and
 * nothing saves it, so process death drops it. It does not print what it holds.
 */
@JvmInline
value class Password(
    val text: String = "",
) {
    override fun toString(): String = "Password"
}
