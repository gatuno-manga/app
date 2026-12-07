//! The `Core` object exposed to Kotlin.

use std::sync::Arc;

#[cfg(feature = "test-probes")]
use gatuno_core::{ErrorCode, UserId};

use crate::{
    account, app, app_lock, authentication, book_details, book_requests, browse, certificates,
    content, core, device, downloads, home, http, images, logging, preferences, profile, progress,
    reader, realtime, session, settings, store,
};

/// Declares the typed fields of `Core`, their accessors and the one function that builds them,
/// all from the list below, which is the tier order: core, capabilities, domains, features,
/// then the app crate.
macro_rules! crates {
    ($($field:ident: $module:ident::$object:ident),+ $(,)?) => {
        /// Entry point of the Rust core. One instance lives for the whole process. It holds
        /// one object per crate, built once in tier order.
        #[derive(Debug, uniffi::Object)]
        pub struct Core {
            $($field: Arc<$module::$object>,)+
        }

        impl Core {
            /// Builds every crate's object in tier order and records each crate's name.
            fn assemble(order: &mut Vec<&'static str>) -> Self {
                Self {
                    $($field: {
                        order.push(stringify!($field));
                        Arc::new($module::$object::build())
                    },)+
                }
            }
        }

        #[uniffi::export]
        impl Core {
            $(
                /// The crate's object, held by `Core`.
                #[must_use]
                pub fn $field(&self) -> Arc<$module::$object> {
                    Arc::clone(&self.$field)
                }
            )+
        }
    };
}

crates! {
    core_info: core::CoreInfo,
    logging: logging::Logging,
    store: store::Store,
    session: session::Session,
    http: http::Http,
    realtime: realtime::Realtime,
    images: images::Images,
    device: device::Device,
    preferences: preferences::Preferences,
    account: account::Account,
    content: content::Content,
    progress: progress::Progress,
    downloads: downloads::Downloads,
    authentication: authentication::Authentication,
    profile: profile::Profile,
    settings: settings::Settings,
    app_lock: app_lock::AppLock,
    home: home::Home,
    browse: browse::Browse,
    book_details: book_details::BookDetails,
    reader: reader::Reader,
    book_requests: book_requests::BookRequests,
    certificates: certificates::Certificates,
    app: app::App,
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

#[uniffi::export]
impl Core {
    /// Creates the core.
    #[uniffi::constructor]
    #[must_use]
    pub fn new() -> Self {
        Self::assemble(&mut Vec::new())
    }

    /// The version of the Rust core, the `gatuno-ffi` crate version.
    #[must_use]
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }
}

// The panic probe lives in its own block because the feature gate applies to the whole
// `#[uniffi::export]` impl. It exists so an instrumented test can check that a Rust
// panic reaches Kotlin as an exception instead of aborting the process.
#[cfg(feature = "test-probes")]
#[uniffi::export]
impl Core {
    /// Unwinds with a known payload. `resume_unwind` rather than `panic!`: the
    /// workspace forbids `clippy::panic`, and unwinding is exactly what the probe checks.
    pub fn probe_panic(&self) {
        std::panic::resume_unwind(Box::new("gatuno-probe"));
    }

    /// Echoes an id back, so an instrumented test can check the round trip as a value class.
    #[must_use]
    pub const fn probe_echo_user_id(&self, user_id: UserId) -> UserId {
        user_id
    }

    /// Fails with `code`, so an instrumented test can check it arrives as its typed subclass.
    ///
    /// # Errors
    ///
    /// Always returns `code`.
    pub const fn probe_fail_with(&self, code: ErrorCode) -> Result<(), ErrorCode> {
        Err(code)
    }
}

#[cfg(test)]
mod tests {
    use super::Core;

    const TIER_ORDER: [&str; 24] = [
        "core_info",
        "logging",
        "store",
        "session",
        "http",
        "realtime",
        "images",
        "device",
        "preferences",
        "account",
        "content",
        "progress",
        "downloads",
        "authentication",
        "profile",
        "settings",
        "app_lock",
        "home",
        "browse",
        "book_details",
        "reader",
        "book_requests",
        "certificates",
        "app",
    ];

    #[test]
    fn crates_are_built_once_in_tier_order() {
        let mut order = Vec::new();
        let _core = Core::assemble(&mut order);
        assert_eq!(order, TIER_ORDER);
    }

    #[test]
    fn version_is_the_crate_version() {
        assert_eq!(Core::new().version(), env!("CARGO_PKG_VERSION"));
    }

    #[cfg(feature = "test-probes")]
    #[test]
    fn probe_unwinds_with_its_payload() {
        let caught = std::panic::catch_unwind(|| Core::new().probe_panic());
        let payload = caught.err().and_then(|boxed| boxed.downcast::<&str>().ok());
        assert_eq!(payload.as_deref(), Some(&"gatuno-probe"));
    }
}
