//! The bootstrap file: its fields, its reads and its atomic rewrites (#402).
//!
//! Rust is the only reader and writer. Every rewrite is a read, a change of fields and a write
//! to a temporary file followed by a rename, and all of them hold [`LOCK`] from the read to the
//! rename, so two rewrites of different fields started at once both hold afterwards.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use gatuno_core::{DeviceId, ServerAddress};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::{BootstrapDir, Config};
use crate::sign_out::ClearSessionPending;

/// The version this build writes, and the highest it reads.
pub const VERSION: u32 = 1;

/// The name of the file in the directory of the config record.
pub const FILE_NAME: &str = "bootstrap.json";

/// The one lock of every rewrite, held from the read to the rename. It is process-wide, so it
/// also orders two handles on the same directory.
static LOCK: Mutex<()> = Mutex::new(());

/// Where the app lands after the last server change (case (d) of #551).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// No landing: the usual start destination.
    None,
    /// The sign-in screen.
    SignIn,
    /// Home.
    Home,
}

/// The landing a pending server change carries in its marker: recovery copies it to the
/// landing field. There is no "none": a change always lands somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerLanding {
    /// The sign-in screen.
    SignIn,
    /// Home.
    Home,
}

impl From<MarkerLanding> for Landing {
    fn from(landing: MarkerLanding) -> Self {
        match landing {
            MarkerLanding::SignIn => Self::SignIn,
            MarkerLanding::Home => Self::Home,
        }
    }
}

/// A server change that was confirmed and not yet finished (#554, #552).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// The address the app is changing to.
    pub server: ServerAddress,
    /// Where the app lands once recovery is done.
    pub landing: MarkerLanding,
}

/// Whether the shell still has to clean up after a server change (#552, #573).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellCleanup {
    /// Nothing to do.
    None,
    /// The shell has not acknowledged its clean-up yet.
    Pending,
}

/// Every field of the file, typed. A rewrite changes a copy of it and writes it back; the
/// fields the app does not know ride along unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The server address, `None` before first set-up.
    pub server: Option<ServerAddress>,
    /// The pending server change, if any.
    pub marker: Option<Marker>,
    /// The landing field.
    pub landing: Landing,
    /// The "shell clean-up pending" field.
    pub shell_cleanup: ShellCleanup,
    /// The "clear session pending" field.
    pub clear_session: ClearSessionPending,
    /// Written once, by the first write, and never changed: no setter.
    device_id: DeviceId,
    unknown: Map<String, Value>,
}

impl State {
    /// The state of a first start: nothing set, the candidate as device id.
    fn first(candidate: &DeviceId) -> Self {
        Self {
            server: None,
            marker: None,
            landing: Landing::None,
            shell_cleanup: ShellCleanup::None,
            clear_session: ClearSessionPending::None,
            device_id: candidate.clone(),
            unknown: Map::new(),
        }
    }

    /// The device id.
    #[must_use]
    pub const fn device_id(&self) -> &DeviceId {
        &self.device_id
    }
}

/// Why the file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    /// The file cannot be read or is not a bootstrap file.
    #[error("the bootstrap file is unreadable")]
    Unreadable,
    /// The file is of a version above [`VERSION`].
    #[error("the bootstrap file is newer than this build")]
    Newer,
}

/// Why a rewrite failed. The file is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    /// The file could not be read, so it is left alone.
    #[error("the bootstrap file is unreadable")]
    Unreadable(ReadError),
    /// The write or the rename failed. The old file is still there.
    #[error("the bootstrap file could not be written")]
    CouldNotSave,
    /// The rename happened, so the file holds the new state, but syncing its directory failed:
    /// a power loss right now could bring the old file back. The change is not undone and is
    /// not reported as lost; the caller decides whether it needs durability.
    #[error("the bootstrap file was replaced but not confirmed durable")]
    NotDurable,
}

/// The file of one directory, with the device id candidate of the config record.
#[derive(Debug, Clone)]
pub struct BootstrapFile {
    path: PathBuf,
    candidate: DeviceId,
}

impl BootstrapFile {
    /// The file the config record names.
    #[must_use]
    pub fn new(config: &Config) -> Self {
        Self::at(&config.bootstrap_dir, config.device_id_candidate.clone())
    }

    /// The file of `dir`.
    #[must_use]
    pub fn at(dir: &BootstrapDir, candidate: DeviceId) -> Self {
        Self {
            path: dir.as_path().join(FILE_NAME),
            candidate,
        }
    }

    /// Reads the file. A missing file is a first start. It takes no lock: a rewrite replaces
    /// the file by a rename, so a read sees the old or the new one whole.
    ///
    /// # Errors
    ///
    /// [`ReadError`] for an unreadable file or a version above the one this build knows.
    pub fn read(&self) -> Result<State, ReadError> {
        read_state(&self.path, &self.candidate)
    }

    /// Changes the file in one rewrite: reads it, runs `change` on its state and writes the
    /// result atomically, all under the lock of the module. `change` returns what the caller
    /// wants back; when it asks to leave the file alone (see [`Keep`]) nothing is written.
    ///
    /// An unreadable file is never overwritten.
    ///
    /// # Errors
    ///
    /// [`UpdateError`]; the file is then as it was.
    pub fn update<T>(&self, change: impl FnOnce(&mut State) -> Keep<T>) -> Result<T, UpdateError> {
        let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = read_state(&self.path, &self.candidate).map_err(UpdateError::Unreadable)?;
        let keep = change(&mut state);
        commit(&self.path, &state, keep)
    }

    /// Sets "clear session pending" (#555): one rewrite, no other field changes.
    ///
    /// # Errors
    ///
    /// [`UpdateError`].
    pub fn set_clear_session_pending(&self) -> Result<(), UpdateError> {
        self.update(mark_clear_session)
    }

    /// Resets "clear session pending" (#555): one rewrite, no other field changes.
    ///
    /// # Errors
    ///
    /// [`UpdateError`].
    pub fn reset_clear_session_pending(&self) -> Result<(), UpdateError> {
        self.update(unmark_clear_session)
    }

    /// The acknowledge call (#552, #573): one rewrite sets the landing field and the "shell
    /// clean-up pending" field to none and changes no other field. It changes nothing in
    /// memory: the landing input the process started with stays.
    ///
    /// # Errors
    ///
    /// [`UpdateError`].
    pub fn acknowledge(&self) -> Result<(), UpdateError> {
        self.update(clear_landing)
    }
}

const fn mark_clear_session(state: &mut State) -> Keep<()> {
    state.clear_session = ClearSessionPending::Pending;
    Keep::Changed(())
}

const fn unmark_clear_session(state: &mut State) -> Keep<()> {
    state.clear_session = ClearSessionPending::None;
    Keep::Changed(())
}

const fn clear_landing(state: &mut State) -> Keep<()> {
    state.landing = Landing::None;
    state.shell_cleanup = ShellCleanup::None;
    Keep::Changed(())
}

/// What a change of [`BootstrapFile::update`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep<T> {
    /// Write the changed state, answer the value.
    Changed(T),
    /// Write nothing, answer the value.
    Unchanged(T),
}

/// The file as it is on disk: strings and nulls, so no Boolean field and no type of this crate.
#[derive(Debug, Serialize, Deserialize)]
struct Document {
    #[serde(default = "current_version")]
    version: u32,
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    marker: Option<RawMarker>,
    #[serde(default)]
    landing: Option<RawLanding>,
    #[serde(default)]
    shell_cleanup: Option<RawPending>,
    #[serde(default)]
    clear_session: Option<RawPending>,
    /// Fields of a later minor change: kept by every rewrite.
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawMarker {
    server: String,
    landing: RawLanding,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawLanding {
    SignIn,
    Home,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawPending {
    Pending,
}

const fn current_version() -> u32 {
    VERSION
}

/// The most bytes of the file that are read: the real one is a few hundred bytes.
const MAX_BYTES: u64 = 1024 * 1024;

/// The bytes of the file, `None` when it does not exist. A file that is not a regular file
/// (a directory, a device), or is larger than [`MAX_BYTES`], is unreadable; a symlink counts as
/// what it points to.
fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, ReadError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ReadError::Unreadable),
    };
    let metadata = file.metadata().map_err(|_| ReadError::Unreadable)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(ReadError::Unreadable);
    }
    let mut bytes = Vec::new();
    // One byte more than the cap, so a file that grew since the check is caught.
    file.take(MAX_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| ReadError::Unreadable)?;
    let within = u64::try_from(bytes.len()).is_ok_and(|length| length <= MAX_BYTES);
    within.then_some(Some(bytes)).ok_or(ReadError::Unreadable)
}

fn read_state(path: &Path, candidate: &DeviceId) -> Result<State, ReadError> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(State::first(candidate));
    };
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| ReadError::Unreadable)?;
    let version = value
        .get("version")
        .map_or_else(|| Some(u64::from(VERSION)), Value::as_u64)
        .ok_or(ReadError::Unreadable)?;
    if version > u64::from(VERSION) {
        return Err(ReadError::Newer);
    }
    let document: Document = serde_json::from_value(value).map_err(|_| ReadError::Unreadable)?;
    if document.version == 0 {
        return Err(ReadError::Unreadable);
    }
    state_of(document, candidate).ok_or(ReadError::Unreadable)
}

fn state_of(document: Document, candidate: &DeviceId) -> Option<State> {
    let server = document
        .server
        .map(|text| ServerAddress::new(&text))
        .transpose()
        .ok()?;
    let device_id = match document.device_id {
        Some(text) => DeviceId::new(&text).ok()?,
        None => candidate.clone(),
    };
    Some(State {
        server,
        marker: document
            .marker
            .as_ref()
            .map(marker_of)
            .map_or(Some(None), |marker| marker.map(Some))?,
        landing: document.landing.map_or(Landing::None, landing_of),
        shell_cleanup: pending_cleanup(document.shell_cleanup),
        clear_session: pending_clear(document.clear_session),
        device_id,
        unknown: document.unknown,
    })
}

const fn pending_cleanup(raw: Option<RawPending>) -> ShellCleanup {
    match raw {
        Some(RawPending::Pending) => ShellCleanup::Pending,
        None => ShellCleanup::None,
    }
}

const fn pending_clear(raw: Option<RawPending>) -> ClearSessionPending {
    match raw {
        Some(RawPending::Pending) => ClearSessionPending::Pending,
        None => ClearSessionPending::None,
    }
}

fn marker_of(raw: &RawMarker) -> Option<Marker> {
    Some(Marker {
        server: ServerAddress::new(&raw.server).ok()?,
        landing: marker_landing(raw.landing),
    })
}

const fn marker_landing(raw: RawLanding) -> MarkerLanding {
    match raw {
        RawLanding::SignIn => MarkerLanding::SignIn,
        RawLanding::Home => MarkerLanding::Home,
    }
}

const fn landing_of(raw: RawLanding) -> Landing {
    match raw {
        RawLanding::SignIn => Landing::SignIn,
        RawLanding::Home => Landing::Home,
    }
}

const fn raw_marker_landing(landing: MarkerLanding) -> RawLanding {
    match landing {
        MarkerLanding::SignIn => RawLanding::SignIn,
        MarkerLanding::Home => RawLanding::Home,
    }
}

fn document_of(state: &State) -> Document {
    Document {
        version: VERSION,
        server: state.server.as_ref().map(ToString::to_string),
        device_id: Some(state.device_id.as_str().to_owned()),
        marker: state.marker.as_ref().map(|marker| RawMarker {
            server: marker.server.to_string(),
            landing: raw_marker_landing(marker.landing),
        }),
        landing: match state.landing {
            Landing::None => None,
            Landing::SignIn => Some(RawLanding::SignIn),
            Landing::Home => Some(RawLanding::Home),
        },
        shell_cleanup: match state.shell_cleanup {
            ShellCleanup::None => None,
            ShellCleanup::Pending => Some(RawPending::Pending),
        },
        clear_session: match state.clear_session {
            ClearSessionPending::None => None,
            ClearSessionPending::Pending => Some(RawPending::Pending),
        },
        unknown: state.unknown.clone(),
    }
}

fn commit<T>(path: &Path, state: &State, keep: Keep<T>) -> Result<T, UpdateError> {
    match keep {
        Keep::Changed(value) => write_atomically(path, state)
            .map(|()| value)
            .map_err(failure_of),
        Keep::Unchanged(value) => Ok(value),
    }
}

/// Where a write stopped.
#[derive(Debug, Clone, Copy)]
enum WriteStop {
    /// Before the rename: the old file stands.
    BeforeRename,
    /// After the rename: the new file stands, its directory entry is not synced.
    AfterRename,
}

const fn failure_of(stop: WriteStop) -> UpdateError {
    match stop {
        WriteStop::BeforeRename => UpdateError::CouldNotSave,
        WriteStop::AfterRename => UpdateError::NotDurable,
    }
}

/// Writes `state` to a temporary file beside `path`, renames it over `path` and syncs the
/// directory, so a power loss right after cannot bring the old file back. A failure before the
/// rename leaves the old file and removes the temporary one.
fn write_atomically(path: &Path, state: &State) -> Result<(), WriteStop> {
    let bytes =
        serde_json::to_vec_pretty(&document_of(state)).map_err(|_| WriteStop::BeforeRename)?;
    let parent = path.parent().ok_or(WriteStop::BeforeRename)?;
    std::fs::create_dir_all(parent).map_err(|_| WriteStop::BeforeRename)?;
    let temporary = path.with_extension("json.tmp");
    let written = write_synced(&temporary, &bytes).and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        // Best effort: a directory in the way, for one, cannot be removed as a file.
        drop(std::fs::remove_file(&temporary));
        return Err(WriteStop::BeforeRename);
    }
    std::fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| WriteStop::AfterRename)
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
