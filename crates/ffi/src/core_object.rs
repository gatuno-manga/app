//! The `Core` object exposed to Kotlin.

use std::sync::Arc;

#[cfg(feature = "test-probes")]
use gatuno_core::{ErrorCode, UserId};
use tokio::runtime::Runtime;

use crate::app_config::AppConfig;
use crate::gate::Gate;
use crate::init_error::InitError;
use crate::start::{Steps, start};
use crate::{
    account, app, app_lock, authentication, book_details, book_requests, browse, certificates,
    content, core, device, downloads, home, http, images, logging, preferences, profile, progress,
    reader, realtime, session, settings, store,
};

/// Entry point of the Rust core. One instance lives for the whole process. It holds one object
/// per crate, built once in tier order, and owns the async runtime.
#[derive(Debug, uniffi::Object)]
pub struct Core {
    crates: crate::start::Crates,
    #[cfg_attr(
        not(feature = "test-probes"),
        expect(
            dead_code,
            reason = "only the probes run a command through Core itself"
        )
    )]
    gate: Gate,
    /// Last, so the objects are dropped while it still runs.
    _runtime: Runtime,
}

/// Declares the accessor of each crate's object, by tier group.
macro_rules! accessors {
    ($($group:ident { $($field:ident: $module:ident::$object:ident),+ $(,)? })+) => {
        #[uniffi::export]
        impl Core {
            $($(
                /// The crate's object, held by `Core`.
                #[must_use]
                pub fn $field(&self) -> Arc<$module::$object> {
                    Arc::clone(&self.crates.$group.$field)
                }
            )+)+

            /// The app crate's object, held by `Core`.
            #[must_use]
            pub fn app(&self) -> Arc<app::App> {
                Arc::clone(&self.crates.app)
            }
        }
    };
}

accessors! {
    capabilities {
        core_info: core::CoreInfo,
        logging: logging::Logging,
        store: store::Store,
        session: session::Session,
        http: http::Http,
        realtime: realtime::Realtime,
        images: images::Images,
        device: device::Device,
    }
    domains {
        preferences: preferences::Preferences,
        account: account::Account,
        content: content::Content,
        progress: progress::Progress,
        downloads: downloads::Downloads,
    }
    features {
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
    }
}

impl Core {
    fn with_steps(config: AppConfig, steps: &Steps) -> Result<Self, InitError> {
        let started = start(config.into(), steps)?;
        Ok(Self {
            crates: started.crates,
            gate: started.gate,
            _runtime: started.runtime,
        })
    }
}

#[uniffi::export]
impl Core {
    /// Builds the core from the config record, in the startup order. Call it off the main
    /// thread, once per process.
    ///
    /// # Errors
    ///
    /// The cause of the first step that failed; nothing is left running then.
    #[uniffi::constructor]
    pub fn new(config: AppConfig) -> Result<Self, InitError> {
        Self::with_steps(config, &Steps::real())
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

    /// Sends a `GET` to `url` through the built client, so an instrumented test can check what
    /// the device's verifier answers.
    ///
    /// # Errors
    ///
    /// The code of the gate or of the failed request.
    pub async fn probe_request(&self, url: String) -> Result<(), ErrorCode> {
        let http = self.crates.capabilities.http.inner();
        self.gate.run(get(http, url)).await
    }
}

/// The request of the probe.
#[cfg(feature = "test-probes")]
async fn get(http: Arc<gatuno_http::Http>, url: String) -> Result<(), ErrorCode> {
    let answer = http.get(&url).send().await;
    answer.map(drop).map_err(gatuno_http::HttpError::code)
}
