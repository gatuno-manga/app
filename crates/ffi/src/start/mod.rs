//! The start order of `Core` (#380).
//!
//! Recovery, the bootstrap entry, the pending session clear, then capabilities, domains,
//! features and the app crate ("Startup" in `docs/architecture/README.md`). A failed step stops
//! the build.

use std::sync::Arc;
use std::time::Duration;

use gatuno_app::bootstrap::{self, Bootstrap, BootstrapFile, FirstSetup};
use gatuno_app::config::{BootstrapDir, Config, CoverDir, PageCacheDir, SettingsFile};
use gatuno_app::global_state::GlobalStates;
use gatuno_app::lock_state::{LockMachine, Parts as LockParts, SignOutRun};
use gatuno_app::navigation::{Navigation, StartInputs};
use gatuno_app::recovery::{self, Cleanup};
use gatuno_app::sign_out::{self, Backing, ClearSessionPending, Ports, SignOut, Signals};
use gatuno_app::wiring::{self, Entries, Wiring};
use gatuno_store::{MigrationSet, Migrations};
use tokio::runtime::{Builder, Handle, Runtime};

use crate::gate::Gate;
use crate::init_error::InitError;
use crate::refresh_port::LateRefreshPort;
use crate::{
    account, app, app_lock, authentication, book_details, book_requests, browse, certificates,
    content, core, device, downloads, home, http, images, logging, preferences, profile, progress,
    reader, realtime, session, settings, store,
};

/// How long a failed start waits for what it spawned.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);

/// The start step of the sign-out flow: the pending value and the config record.
pub type PendingClear = Box<dyn Fn(ClearSessionPending, &Config) -> Result<(), InitError>>;

/// A step that reads the config record.
pub type Step<T> = Box<dyn Fn(&Config) -> Result<T, InitError>>;

/// The steps of a start that are not crate builds. `Core::new` runs [`Steps::real`]; a test
/// hands in stand-ins.
pub struct Steps {
    /// Startup recovery (#552).
    pub recovery: Step<()>,
    /// The bootstrap entry (#402).
    pub bootstrap: Step<Bootstrap>,
    /// The start step of the sign-out flow (#555).
    pub pending_clear: PendingClear,
    /// The migration sets of the crates that own tables.
    pub migrations: Box<dyn Fn() -> Vec<MigrationSet>>,
    /// Called with a crate's name right before it is built.
    pub building: Box<dyn Fn(&'static str)>,
}

impl std::fmt::Debug for Steps {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Steps").finish_non_exhaustive()
    }
}

impl Steps {
    /// The steps of the app.
    #[must_use]
    pub fn real() -> Self {
        Self {
            recovery: Box::new(recover),
            bootstrap: Box::new(read_bootstrap),
            pending_clear: Box::new(clear_pending),
            migrations: Box::new(migration_sets),
            building: Box::new(drop),
        }
    }
}

/// The sets of the crates that own tables.
fn migration_sets() -> Vec<MigrationSet> {
    vec![
        gatuno_images::Images::set(),
        gatuno_account::Account::set(),
        gatuno_content::Content::set(),
        gatuno_downloads::Downloads::set(),
        gatuno_progress::Progress::set(),
        gatuno_book_requests::BookRequests::set(),
        gatuno_browse::Browse::set(),
    ]
}

fn recover(config: &Config) -> Result<(), InitError> {
    recovery::run(config).map_err(|reason| InitError::RecoveryFailed { reason })
}

fn read_bootstrap(config: &Config) -> Result<Bootstrap, InitError> {
    bootstrap::entry(config).map_err(|_| InitError::BootstrapUnreadable)
}

fn clear_pending(pending: ClearSessionPending, config: &Config) -> Result<(), InitError> {
    sign_out::start(pending, config).map_err(|_| InitError::SecretStoreUnavailable)
}

/// Declares the objects of one tier group. The fields of the three groups and `app`, in this
/// order, are the tier order.
macro_rules! tier {
    ($(#[$meta:meta])* $group:ident { $($field:ident: $module:ident::$object:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug)]
        pub struct $group {
            $(
                /// The crate's object.
                pub $field: Arc<$module::$object>,
            )+
        }
    };
}

tier! {
    /// The core crate and the capability crates.
    Capabilities {
        core_info: core::CoreInfo,
        logging: logging::Logging,
        store: store::Store,
        session: session::Session,
        http: http::Http,
        realtime: realtime::Realtime,
        images: images::Images,
        device: device::Device,
    }
}

tier! {
    /// The domain crates.
    Domains {
        preferences: preferences::Preferences,
        account: account::Account,
        content: content::Content,
        progress: progress::Progress,
        downloads: downloads::Downloads,
    }
}

tier! {
    /// The feature crates.
    Features {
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

/// The objects of every crate.
#[derive(Debug)]
pub struct Crates {
    /// Core and capabilities.
    pub capabilities: Capabilities,
    /// Domains.
    pub domains: Domains,
    /// Features.
    pub features: Features,
    /// The app crate.
    pub app: Arc<app::App>,
    /// The lifecycle and network wiring (#588): held for the life of `Core`, which stops it
    /// when the crates are dropped. It starts here, headless, with no Activity.
    pub wiring: Wiring,
}

/// What a finished start hands to `Core`.
#[derive(Debug)]
pub struct Started {
    /// The crate objects. Declared before the runtime, so they are dropped first.
    pub crates: Crates,
    /// The gate every command passes.
    pub gate: Gate,
    /// The runtime of the Rust core.
    pub runtime: Runtime,
}

/// Runs the start order. On an error everything built is dropped and the runtime is stopped
/// before the error is returned.
///
/// # Errors
///
/// The cause of the first step that failed.
pub fn start(config: Config, steps: &Steps) -> Result<Started, InitError> {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .thread_name("gatuno-core")
        .build()
        .map_err(|_| InitError::NetworkUnavailable)?;
    let gate = Gate::new(runtime.handle().clone());
    let built = {
        // The crates may spawn from their `build()`.
        let _context = runtime.enter();
        build(config, steps, &gate)
    };
    match built {
        Ok(crates) => Ok(Started {
            crates,
            gate,
            runtime,
        }),
        Err(error) => {
            runtime.shutdown_timeout(SHUTDOWN_LIMIT);
            Err(error)
        }
    }
}

/// What every crate build gets: the gate, after the step is noted.
struct Order<'build> {
    steps: &'build Steps,
    gate: &'build Gate,
}

impl Order<'_> {
    fn gate_for(&self, name: &'static str) -> Gate {
        (self.steps.building)(name);
        self.gate.clone()
    }
}

fn build(config: Config, steps: &Steps, gate: &Gate) -> Result<Crates, InitError> {
    (steps.recovery)(&config)?;
    logging::Logging::install(config.log_dir.as_path());
    let found = (steps.bootstrap)(&config)?;
    (steps.pending_clear)(found.clear_session, &config)?;

    let each = Order { steps, gate };
    let file = BootstrapFile::new(&config);
    // `capabilities` takes the record, and `preferences` is built after it.
    let settings = home_of(&config);
    let capabilities = capabilities(config, &found, &each)?;
    let domains = domains(&capabilities, &each, &settings);
    let entries = Entries::new(capabilities.session.inner(), capabilities.http.inner());
    let wiring = wiring::start(&Handle::current(), &capabilities.device.inner(), &entries);
    let parts = app_parts(&found, file, (&capabilities, &domains, &settings));
    let features = features(&each, (&capabilities, &domains, &settings));
    Ok(Crates {
        capabilities,
        domains,
        features,
        app: Arc::new(app::App::build(each.gate_for("app"), parts)),
        wiring,
    })
}

/// What the domains and features are built beside the capabilities: files and directories.
fn home_of(config: &Config) -> Home {
    Home {
        settings_file: config.settings_file.clone(),
        secrets: Arc::clone(&config.secret_store),
        bootstrap_dir: config.bootstrap_dir.clone(),
        download_dir: config.download_dir.as_path().to_path_buf(),
        // Beside the page cache and not in it: the page cache sweeps what it does not know.
        documents_dir: config.page_cache_dir.as_path().with_file_name("documents"),
    }
}

/// What the app object is built over: the landing, first set-up and the navigation state.
fn app_parts(
    found: &Bootstrap,
    file: BootstrapFile,
    (built, domains, home): (&Capabilities, &Domains, &Home),
) -> app::Parts {
    let sign_out = Arc::new(sign_out_of(built, domains, (home, file.clone())));
    // A sign-out whose wipe did not finish is finished before anything reads the data.
    Handle::current().block_on(sign_out.finish_wipes());
    let navigation = navigation(built, domains, found);
    let lock = lock_of((built, domains), &sign_out, navigation.clone());
    app::Parts {
        landing: found.landing,
        cleanup: Cleanup::read(file.clone()),
        setup: FirstSetup::new(file, built.http.inner()),
        navigation,
        sign_out,
        lock,
        global_states: GlobalStates::start(
            &Handle::current(),
            built.http.inner(),
            built.session.inner().auth_state(),
        ),
    }
}

/// The navigation state over the auth state of `session`, the saved server and the lock value
/// at start (#551).
fn navigation(built: &Capabilities, domains: &Domains, found: &Bootstrap) -> Navigation {
    let lock = domains.preferences.shared_settings().watch_lock().current();
    let inputs = StartInputs {
        server: found.server.clone(),
        landing: found.landing,
        lock: lock.state(),
    };
    Navigation::start(
        &Handle::current(),
        built.session.inner().auth_state(),
        &inputs,
    )
}

/// The lock state machine over the lock values, the prompt gate and the sign-out sequence (#429).
fn lock_of(
    (built, domains): (&Capabilities, &Domains),
    sign_out: &Arc<SignOut>,
    navigation: Navigation,
) -> LockMachine {
    let sign_out: Arc<dyn SignOutRun> = sign_out.clone();
    let parts = LockParts {
        settings: domains.preferences.shared_settings(),
        device: built.device.inner(),
        sign_out,
    };
    LockMachine::start(&Handle::current(), parts, navigation)
}

/// The sign-out sequence over the objects it calls, following the session on this runtime.
fn sign_out_of(
    built: &Capabilities,
    domains: &Domains,
    (home, file): (&Home, BootstrapFile),
) -> SignOut {
    let session = built.session.inner();
    let signals = Signals {
        auth: session.auth_state(),
        saved_sign_ins: session.saved_sign_ins(),
        session_ended: session.session_ended(),
    };
    let ports = Ports::over(Backing {
        session,
        secrets: Arc::clone(&home.secrets),
        file,
        http: built.http.inner(),
        realtime: built.realtime.inner(),
        account: domains.account.inner(),
        content: domains.content.inner(),
        covers: Arc::new(gatuno_content::Covers::build(
            built.store.database(),
            built.images.inner(),
        )),
        bootstrap_dir: home.bootstrap_dir.clone(),
        progress: domains.progress.inner(),
        engine: Some(domains.downloads.engine()),
    });
    SignOut::build(ports, signals, &Handle::current())
}

fn capabilities(
    config: Config,
    found: &Bootstrap,
    each: &Order<'_>,
) -> Result<Capabilities, InitError> {
    let core_info = Arc::new(core::CoreInfo::build(each.gate_for("core_info")));
    let logging = Arc::new(logging::Logging::build(each.gate_for("logging")));
    let sets = (each.steps.migrations)();
    let store = store::Store::open(each.gate_for("store"), config.store_dir.as_path(), &sets)?;
    // The port's slot is filled after `http`, which implements it.
    let port = Arc::new(LateRefreshPort::default());
    let secrets = config.secret_store;
    let slot = Arc::<LateRefreshPort>::clone(&port);
    let session = session::Session::open(each.gate_for("session"), secrets, slot)?;
    let (client, broker) = clients(&session, found);
    let http = http::Http::open(each.gate_for("http"), client)?;
    port.fill(http.inner().refresh_port());
    let (prompt, start) = (config.biometric_prompt, config.device_start);
    let images = images_of((&config.cover_dir, &config.page_cache_dir), &store, &http);

    Ok(Capabilities {
        core_info,
        logging,
        store: Arc::new(store),
        session: Arc::new(session),
        http: Arc::new(http),
        realtime: Arc::new(realtime::Realtime::open(each.gate_for("realtime"), broker)?),
        images: Arc::new(images::Images::over(each.gate_for("images"), images)),
        device: Arc::new(device::Device::over(each.gate_for("device"), prompt, start)),
    })
}

/// What the two network clients are built from: the session, the server of the bootstrap file
/// and the device id.
fn clients(
    session: &session::Session,
    found: &Bootstrap,
) -> (gatuno_http::Config, gatuno_realtime::Config) {
    let (server, device_id) = (found.server.clone(), found.device_id.as_str());
    (
        gatuno_http::Config::new(session.inner(), server.clone(), device_id),
        gatuno_realtime::Config::new(session.inner(), server, device_id),
    )
}

/// The images capability over the store, with the eviction of the start run once.
fn images_of(
    dirs: (&CoverDir, &PageCacheDir),
    store: &store::Store,
    http: &http::Http,
) -> Arc<gatuno_images::Images> {
    let directories = image_directories(dirs.0, dirs.1);
    let images = gatuno_images::Images::build(directories, store.database(), http.inner());
    let images = Arc::new(images);
    evict_stale_books(&store.database(), &images);
    images
}

/// The eviction of the start: books not read or written for 90 days leave with their covers,
/// unless a cover is pinned. A failure is logged and never stops the start.
fn evict_stale_books(database: &Arc<gatuno_store::Database>, images: &Arc<gatuno_images::Images>) {
    let covers = gatuno_content::Covers::build(Arc::clone(database), Arc::clone(images));
    let evicted = covers.evict_stale(std::time::SystemTime::now());
    evicted.map_or_else(|_| eviction_failed(), evicted_books);
}

fn evicted_books(evicted: usize) {
    tracing::info!(evicted, "stale books evicted");
}

fn eviction_failed() {
    tracing::warn!("the eviction of stale books failed");
}

/// What the reader is built over: `content`, the downloaded copies, the page cache and the
/// runtime its screens load on. `build` runs inside the runtime, so the handle is the current one.
fn reader_wiring(
    built: &Capabilities,
    domains: &Domains,
    documents: std::path::PathBuf,
) -> gatuno_reader::Wiring {
    let content = domains.content.inner();
    let reading = gatuno_downloads::Reading::build(domains.downloads.inner(), Arc::clone(&content));
    gatuno_reader::Wiring {
        content,
        reading: Arc::new(reading),
        images: built.images.inner(),
        progress: domains.progress.inner(),
        http: built.http.inner(),
        documents,
        runtime: Handle::current(),
    }
}

/// What authentication is built over: the session, the client and the runtime its submits run on.
fn authentication_wiring(built: &Capabilities) -> gatuno_authentication::Wiring {
    gatuno_authentication::Wiring {
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    }
}

/// What the book details are built over: the three domains the screen joins, the session whose
/// scope a screen is opened in and the client, which says when the server answers again. `build`
/// runs inside the runtime.
fn book_details_wiring(built: &Capabilities, domains: &Domains) -> gatuno_book_details::Wiring {
    gatuno_book_details::Wiring {
        content: domains.content.inner(),
        downloads: domains.downloads.inner(),
        progress: domains.progress.inner(),
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    }
}

/// What browse is built over: the store, `content`, the session whose scope the list is held under,
/// the client whose reachability it follows and the runtime its screens load on. `build` runs inside the runtime, so the handle is the current one.
fn browse_wiring(built: &Capabilities, domains: &Domains) -> gatuno_browse::Wiring {
    gatuno_browse::Wiring {
        database: built.store.database(),
        content: domains.content.inner(),
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    }
}

/// What the home is built over: `content`, `progress`, the session and the client, and the
/// runtime its screens load on. `build` runs inside the runtime, so the handle is the current one.
fn home_wiring(built: &Capabilities, domains: &Domains) -> gatuno_home::Wiring {
    gatuno_home::Wiring {
        content: domains.content.inner(),
        progress: domains.progress.inner(),
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    }
}

/// The profile page, over `account`, the session and the client, and the runtime its screens
/// work on. `build` runs inside the runtime, so the handle is the current one.
fn profile_of(gate: Gate, (built, domains): (&Capabilities, &Domains)) -> Arc<profile::Profile> {
    let wiring = gatuno_profile::Wiring {
        account: domains.account.inner(),
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    };
    Arc::new(profile::Profile::build(gate, wiring))
}

/// The book requests, over the store, the session, the client and the runtime their tasks run on.
/// `build` runs inside the runtime, so the handle is the current one.
fn book_requests_of(gate: Gate, built: &Capabilities) -> Arc<book_requests::BookRequests> {
    let wiring = gatuno_book_requests::Wiring {
        database: built.store.database(),
        session: built.session.inner(),
        http: built.http.inner(),
        runtime: Handle::current(),
    };
    Arc::new(book_requests::BookRequests::build(gate, wiring))
}

/// The two directories of the config record that `images` writes in.
fn image_directories(covers: &CoverDir, pages: &PageCacheDir) -> gatuno_images::Directories {
    gatuno_images::Directories {
        covers: covers.as_path().to_path_buf(),
        pages: pages.as_path().to_path_buf(),
    }
}

/// What `account` is built over: the store, the session and the client.
fn account_wiring(built: &Capabilities) -> gatuno_account::Wiring {
    gatuno_account::Wiring {
        database: built.store.database(),
        session: built.session.inner(),
        http: built.http.inner(),
    }
}

/// What `content` is built over: the store, the session, the client and the settings.
fn content_wiring(
    built: &Capabilities,
    settings: Arc<gatuno_preferences::Settings>,
) -> gatuno_content::Wiring {
    gatuno_content::Wiring {
        settings,
        database: built.store.database(),
        session: built.session.inner(),
        http: built.http.inner(),
    }
}

/// What the domain crates are built over besides the capabilities: the settings file and the
/// secret store, which is where `preferences` keeps its values, and the download directory.
struct Home {
    settings_file: SettingsFile,
    secrets: Arc<dyn gatuno_session::SecretStore>,
    bootstrap_dir: BootstrapDir,
    download_dir: std::path::PathBuf,
    documents_dir: std::path::PathBuf,
}

/// What `downloads` is built over: the store, `content`, the cover pins, the directory and the
/// session whose user owns the records.
fn downloads_wiring(
    built: &Capabilities,
    content: &Arc<gatuno_content::Content>,
    directory: std::path::PathBuf,
) -> gatuno_downloads::Wiring {
    let covers = gatuno_content::StoredCovers::new(built.store.database(), built.images.inner());
    gatuno_downloads::Wiring {
        directory,
        database: built.store.database(),
        content: Arc::clone(content),
        covers: Arc::new(covers),
        session: built.session.inner(),
    }
}

/// What the download engine is built over: `content`, the client, the session, the settings
/// whose rules it applies, the device whose network it reads, and the directory.
fn transfer_wiring(
    (built, content): (&Capabilities, &Arc<gatuno_content::Content>),
    (settings, directory): (Arc<gatuno_preferences::Settings>, std::path::PathBuf),
) -> gatuno_downloads::TransferWiring {
    gatuno_downloads::TransferWiring {
        content: Arc::clone(content),
        http: built.http.inner(),
        session: built.session.inner(),
        directory,
        settings,
        device: built.device.inner(),
    }
}

/// What the automatic download of new chapters is built over: the store, the session whose user
/// owns the ledger, the client the chapters are listed through, and the device whose lifecycle
/// makes a check due.
fn auto_wiring(built: &Capabilities) -> gatuno_downloads::AutoWiring {
    gatuno_downloads::AutoWiring {
        database: built.store.database(),
        session: built.session.inner(),
        http: built.http.inner(),
        device: built.device.inner(),
    }
}

/// The downloads object and the engine that runs its queue.
fn downloads_object(
    (gate, built): (Gate, &Capabilities),
    (content, settings): (
        &Arc<gatuno_content::Content>,
        Arc<gatuno_preferences::Settings>,
    ),
    directory: &std::path::Path,
) -> downloads::Downloads {
    let directory = directory.to_path_buf();
    let wiring = downloads_wiring(built, content, directory.clone());
    let transfer = transfer_wiring((built, content), (settings, directory));
    let auto = auto_wiring(built);
    downloads::Downloads::build(gate, wiring, (transfer, auto))
}

fn progress_object(each: &Order<'_>, built: &Capabilities) -> progress::Progress {
    let gate = each.gate_for("progress");
    progress::Progress::build(gate, built.store.database(), built.session.inner())
}

fn domains(built: &Capabilities, each: &Order<'_>, home: &Home) -> Domains {
    let preferences = preferences::Preferences::open(
        each.gate_for("preferences"),
        home.settings_file.as_path(),
        Arc::clone(&home.secrets),
    );
    let account = account::Account::open(each.gate_for("account"), account_wiring(built));
    let content = content::Content::build(
        each.gate_for("content"),
        content_wiring(built, preferences.shared_settings()),
    );
    let progress = progress_object(each, built);
    let downloads = downloads_object(
        (each.gate_for("downloads"), built),
        (&content.inner(), preferences.shared_settings()),
        &home.download_dir,
    );
    Domains {
        preferences: Arc::new(preferences),
        account: Arc::new(account),
        content: Arc::new(content),
        progress: Arc::new(progress),
        downloads: Arc::new(downloads),
    }
}

fn features(
    each: &Order<'_>,
    (built, domains, home): (&Capabilities, &Domains, &Home),
) -> Features {
    let gate = |name| each.gate_for(name);
    Features {
        authentication: Arc::new(authentication::Authentication::build(
            gate("authentication"),
            authentication_wiring(built),
        )),
        profile: profile_of(gate("profile"), (built, domains)),
        settings: Arc::new(settings::Settings::build(gate("settings"))),
        app_lock: Arc::new(app_lock::AppLock::build(gate("app_lock"))),
        home: Arc::new(home::Home::build(gate("home"), home_wiring(built, domains))),
        browse: Arc::new(browse::Browse::build(
            gate("browse"),
            browse_wiring(built, domains),
        )),
        book_details: Arc::new(book_details::BookDetails::build(
            gate("book_details"),
            book_details_wiring(built, domains),
        )),
        reader: Arc::new(reader::Reader::build(
            gate("reader"),
            reader_wiring(built, domains, home.documents_dir.clone()),
        )),
        book_requests: book_requests_of(gate("book_requests"), built),
        certificates: Arc::new(certificates::Certificates::build(gate("certificates"))),
    }
}

#[cfg(test)]
mod tests;
