//! JNI entry that hands the Android `Context` to rustls-platform-verifier.
//!
//! The verifier calls back into the JVM (system and user-installed CAs), so it must be
//! initialised once before the first TLS connection. Its JVM half keeps the CAs it read at the
//! first check until the process ends, also for a verifier built later (#921), so the app ends the
//! process when the CAs changed (#924). Kotlin calls it from
//! `GatunoApplication.onCreate`, which runs without an Activity (#331 decision 8).

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject};
use jni::{EnvUnowned, jni_mangle};

/// `com.gatuno.core.PlatformVerifier.init(context)`. A failure or panic is thrown to
/// Kotlin as a `RuntimeException`, never unwound across the JNI boundary.
#[jni_mangle("com.gatuno.core.PlatformVerifier")]
pub fn init<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) {
    unowned_env
        .with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<ThrowRuntimeExAndDefault>();
}
