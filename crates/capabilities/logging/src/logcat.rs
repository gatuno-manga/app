//! The logcat sink, tagged with the crate name. Android only.

use crate::LineSink;

/// The tag of every logcat line.
#[cfg(target_os = "android")]
const TAG: &str = "gatuno-logging";

/// Writes lines to logcat through `android_logger`, which holds the call into liblog.
#[cfg(target_os = "android")]
#[derive(Debug)]
struct Logcat;

#[cfg(target_os = "android")]
impl LineSink for Logcat {
    fn write(&self, level: tracing::Level, line: &str) {
        let priority = match level {
            tracing::Level::ERROR => log::Level::Error,
            tracing::Level::WARN => log::Level::Warn,
            tracing::Level::INFO => log::Level::Info,
            tracing::Level::DEBUG => log::Level::Debug,
            tracing::Level::TRACE => log::Level::Trace,
        };
        log::log!(priority, "{line}");
    }
}

/// The logcat sink on Android; hosts have none.
#[cfg(target_os = "android")]
#[must_use]
pub fn sink() -> Option<Box<dyn LineSink>> {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag(TAG)
            .with_max_level(log::LevelFilter::Trace),
    );
    Some(Box::new(Logcat))
}

/// The logcat sink on Android; hosts have none.
#[cfg(not(target_os = "android"))]
#[must_use]
pub fn sink() -> Option<Box<dyn LineSink>> {
    None
}
