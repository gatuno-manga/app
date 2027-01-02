//! The `Core` object exposed to Kotlin.

use std::sync::Arc;

#[cfg(feature = "test-probes")]
use gatuno_core::{BookId, ErrorCode, UserId};
use tokio::runtime::Runtime;
#[cfg(feature = "test-probes")]
use tokio::sync::watch;

use crate::app_config::AppConfig;
use crate::gate::Gate;
use crate::init_error::InitError;
#[cfg(feature = "test-probes")]
use crate::probe_screen::ProbeScreen;
use crate::start::{Steps, start};
use crate::{
    account, app, app_lock, authentication, book_details, book_requests, browse, certificates,
    content, core, device, downloads, home, http, images, library, logging, preferences, profile,
    progress, reader, realtime, session, settings, store,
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
    /// How many screen objects of the probe are alive (#587).
    #[cfg(feature = "test-probes")]
    probe_screens: watch::Sender<u32>,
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
        library: library::LibraryShelf,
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
            #[cfg(feature = "test-probes")]
            probe_screens: watch::Sender::new(0),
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

    /// Queues every chapter the server lists for `book`, as "Download all" does, and first reads
    /// the book from the server, as its screen does. The device tests of the downloads drive the
    /// queue with it (#762): no exported command queues a chapter by its own.
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when the book could not be read or queued.
    pub async fn probe_download_book(&self, book: BookId) -> Result<(), ErrorCode> {
        let domains = &self.crates.domains;
        let (content, downloads) = (domains.content.inner(), domains.downloads.inner());
        self.gate.run(download(content, downloads, book)).await
    }

    /// Lets the chapters of every book type download on mobile data (#852): no exported command
    /// changes a download rule yet.
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when the settings could not be written.
    pub async fn probe_allow_mobile_data(&self) -> Result<(), ErrorCode> {
        let settings = self.crates.domains.preferences.shared_settings();
        self.gate.run(allow_mobile_data(settings)).await
    }

    /// Stores a sign-in with `access`, the token of a user, on the configured server (#762): the
    /// session is what decides whose queue runs, and no exported command signs in yet.
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when no server is set or the tokens were not stored.
    pub async fn probe_sign_in(&self, access: String) -> Result<(), ErrorCode> {
        let capabilities = &self.crates.capabilities;
        let (http, session) = (capabilities.http.inner(), capabilities.session.inner());
        self.gate.run(sign_in(http, session, access)).await
    }

    /// A screen object built from `start`, as a feature object builds one from the inputs of
    /// its destination (#587). Kotlin closes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn probe_screen(&self, start: i32) -> Result<Arc<ProbeScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(ProbeScreen::open(
            self.gate.clone(),
            &self.probe_screens,
            start,
        ))
    }

    /// How many probe screens are alive: an object that was not closed counts, and so does a
    /// subscription to its state that was not cancelled.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn probe_screen_count(&self) -> Result<u32, ErrorCode> {
        self.gate.enter()?;
        Ok(*self.probe_screens.borrow())
    }

    /// Waits until no probe screen is alive. Rust drops a cancelled subscription on its own
    /// runtime, so a test waits here instead of reading the count too early.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn probe_screens_closed(&self) -> Result<(), ErrorCode> {
        let live = self.probe_screens.clone();
        self.gate.run_cancellable(none_left(live)).await
    }
}

/// The rule of the probe. The write is of the settings file, so it is off the thread of the runtime.
#[cfg(feature = "test-probes")]
async fn allow_mobile_data(settings: Arc<gatuno_preferences::Settings>) -> Result<(), ErrorCode> {
    let written = tokio::task::spawn_blocking(move || allow_every_type(&settings)).await;
    let written = written.map_err(|_| ErrorCode::Transient)?;
    written.map_err(|_| ErrorCode::Transient)
}

#[cfg(feature = "test-probes")]
fn allow_every_type(
    settings: &gatuno_preferences::Settings,
) -> Result<(), gatuno_preferences::PreferencesError> {
    let anywhere = gatuno_preferences::DownloadNetwork::WifiAndMobile;
    let mut types = gatuno_preferences::BookType::ALL.into_iter();
    types.try_for_each(|kind| settings.set_download_rule(kind, anywhere))
}

/// The wait of the probe.
#[cfg(feature = "test-probes")]
async fn none_left(live: watch::Sender<u32>) -> Result<(), ErrorCode> {
    ProbeScreen::none_left(live).await;
    Ok(())
}

/// The queueing of the probe.
#[cfg(feature = "test-probes")]
async fn download(
    content: Arc<gatuno_content::Content>,
    downloads: Arc<gatuno_downloads::Downloads>,
    book: BookId,
) -> Result<(), ErrorCode> {
    let read = content.book_details(&book).await;
    read.map_err(|_| ErrorCode::Transient)?;
    let whole = gatuno_downloads::Selection::Book(book);
    let queued = downloads
        .apply(gatuno_downloads::Request::Download, &whole)
        .await;
    queued.map(drop).map_err(|_| ErrorCode::Transient)
}

/// The sign-in of the probe. The write is of the secret store, so it is off the thread of the
/// runtime.
#[cfg(feature = "test-probes")]
async fn sign_in(
    http: Arc<gatuno_http::Http>,
    session: Arc<gatuno_session::Session>,
    access: String,
) -> Result<(), ErrorCode> {
    let server = http.base_url().ok_or(ErrorCode::Transient)?;
    let held = gatuno_session::Credentials::new(
        server.origin().clone(),
        gatuno_session::Token::new(access),
        gatuno_session::Token::new("probe-refresh"),
    );
    let stored = tokio::task::spawn_blocking(move || session.store_sign_in(held)).await;
    let stored = stored.map_err(|_| ErrorCode::Transient)?;
    stored.map_err(|_| ErrorCode::Transient)
}

/// The request of the probe.
#[cfg(feature = "test-probes")]
async fn get(http: Arc<gatuno_http::Http>, url: String) -> Result<(), ErrorCode> {
    let answer = http.get(&url).send().await;
    answer.map(drop).map_err(gatuno_http::HttpError::code)
}
