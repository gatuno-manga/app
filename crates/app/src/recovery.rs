//! Startup recovery and the whole-directory wipe (#552).
//!
//! [`run`] is the first step of the start order. It is a function of the config record only:
//! it reads the bootstrap file, opens no database and builds no crate. With no marker it
//! changes nothing but the trash sweep. With a marker it performs step 8 of the server change,
//! in this order:
//!
//! 1. each wiped root (store, covers, page cache, downloads, logs) moves whole to its trash
//!    sibling, and the parent directory is synced;
//! 2. the session secrets are cleared in the secret store (the protected settings stay);
//! 3. one atomic rewrite of the bootstrap file switches the URL, clears the marker, copies its
//!    landing, sets "shell clean-up pending" and leaves "clear session pending" as it was.
//!
//! Every step is idempotent (a missing source counts as done) and the URL changes last, so a
//! stop at any point is finished by the next run, and the new URL is never active while old
//! data or old secrets remain. A bootstrap file that cannot be read, or is newer than this
//! build, is not rewritten and holds no marker for recovery: the bootstrap entry reports it.
//!
//! The wipe deletes only the paths of the config record, which the app builds from its own
//! home. A record whose paths are not absolute, not siblings of their trash, not distinct, or
//! that would remove the bootstrap file or the settings file, is refused before any change.
//! Nothing follows a symlink: a link is unlinked, never entered.

use std::collections::HashSet;
use std::fmt;
use std::io::{Error as IoError, ErrorKind, Result as IoResult};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use gatuno_session::Owner;

use crate::bootstrap::{BootstrapFile, Keep, ShellCleanup, State, UpdateError};
use crate::config::Config;

/// Why recovery could not finish. The marker stays, so the next start runs it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryError {
    /// The device has no space left.
    #[error("storage full")]
    StorageFull,
    /// A file operation failed.
    #[error("input/output error")]
    InputOutput,
    /// The secret store refused or could not answer.
    #[error("secret store unavailable")]
    SecretStoreUnavailable,
}

/// A wiped root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Root {
    /// The store directory.
    Store,
    /// The cover directory.
    Covers,
    /// The page-cache directory.
    PageCache,
    /// The download directory.
    Downloads,
    /// The log directory.
    Logs,
}

/// A step of recovery, named for the stop hook of [`Operations`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// A root has been moved to its trash (or was missing).
    Moved(Root),
    /// The session secrets have been cleared.
    SecretsCleared,
    /// The bootstrap file has been rewritten.
    FileWritten,
}

impl Step {
    /// Every step, in order.
    pub const ALL: [Self; 7] = [
        Self::Moved(Root::Store),
        Self::Moved(Root::Covers),
        Self::Moved(Root::PageCache),
        Self::Moved(Root::Downloads),
        Self::Moved(Root::Logs),
        Self::SecretsCleared,
        Self::FileWritten,
    ];
}

/// What [`Operations::after`] decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Go on with the next step.
    Continue,
    /// Stop here, as a killed process would.
    Halt,
}

/// The file operations of the wipe, so a test can fail one or stop between steps.
pub trait Operations: Send + Sync + fmt::Debug {
    /// Renames `source` to `target`.
    ///
    /// # Errors
    ///
    /// The I/O error of the rename.
    fn rename(&self, source: &Path, target: &Path) -> IoResult<()>;

    /// Deletes the tree at `path`, never following a symlink. A missing path is done.
    ///
    /// # Errors
    ///
    /// The I/O error that stopped the delete.
    fn remove_tree(&self, path: &Path) -> IoResult<()>;

    /// Syncs a directory, so a rename in it survives a power loss.
    ///
    /// # Errors
    ///
    /// The I/O error of the sync.
    fn sync_directory(&self, path: &Path) -> IoResult<()>;

    /// Called right before the bootstrap file is rewritten.
    ///
    /// # Errors
    ///
    /// An error here stops recovery with its cause, as a full disk would.
    fn before_switch(&self) -> IoResult<()>;

    /// Called after each step. [`Flow::Halt`] ends the run there.
    fn after(&self, step: Step) -> Flow;
}

/// The real operations on the filesystem.
#[derive(Debug, Clone, Copy)]
pub struct Real;

impl Operations for Real {
    fn rename(&self, source: &Path, target: &Path) -> IoResult<()> {
        std::fs::rename(source, target)
    }

    fn remove_tree(&self, path: &Path) -> IoResult<()> {
        remove_tree(path)
    }

    fn sync_directory(&self, path: &Path) -> IoResult<()> {
        std::fs::File::open(path)?.sync_all()
    }

    fn before_switch(&self) -> IoResult<()> {
        Ok(())
    }

    fn after(&self, _step: Step) -> Flow {
        Flow::Continue
    }
}

/// How a run ended.
#[derive(Debug)]
pub enum Outcome {
    /// Recovery finished; the trash sweep runs in the background.
    Finished(Sweep),
    /// An injected stop ended the run after this step.
    Halted(Step),
}

/// The background sweep of the trash directories.
#[derive(Debug)]
pub struct Sweep(Option<JoinHandle<()>>);

impl Sweep {
    /// Waits for the sweep to end. Recovery never does; tests do.
    pub fn wait(self) {
        self.0.into_iter().for_each(|handle| drop(handle.join()));
    }
}

/// The recovery step. A function of the config record only: it opens no database and builds no
/// crate. The trash sweep runs in the background and does not delay the return.
///
/// # Errors
///
/// [`RecoveryError`] when a step could not finish; the marker and the old URL stay.
pub fn run(config: &Config) -> Result<(), RecoveryError> {
    let operations: Arc<dyn Operations> = Arc::new(Real);
    run_with(config, &operations).map(drop)
}

/// [`run`] over the given operations.
///
/// # Errors
///
/// [`RecoveryError`] when a step could not finish.
pub fn run_with(
    config: &Config,
    operations: &Arc<dyn Operations>,
) -> Result<Outcome, RecoveryError> {
    let pairs = pairs(config);
    validate(config, &pairs)?;
    let file = BootstrapFile::new(config);
    let plan = Plan {
        config,
        pairs: &pairs,
        file: &file,
        operations: operations.as_ref(),
    };
    let halted = if has_marker(&file) {
        complete(&plan)?
    } else {
        None
    };
    Ok(halted.map_or_else(
        || Outcome::Finished(sweep(&pairs, operations)),
        Outcome::Halted,
    ))
}

/// A wiped root and its trash.
struct Pair<'config> {
    root: Root,
    wiped: &'config Path,
    trash: &'config Path,
}

fn pairs(config: &Config) -> [Pair<'_>; 5] {
    macro_rules! pair {
        ($root:ident, $wiped:ident, $trash:ident) => {
            Pair {
                root: Root::$root,
                wiped: config.$wiped.as_path(),
                trash: config.$trash.as_path(),
            }
        };
    }
    [
        pair!(Store, store_dir, store_trash),
        pair!(Covers, cover_dir, cover_trash),
        pair!(PageCache, page_cache_dir, page_cache_trash),
        pair!(Downloads, download_dir, download_trash),
        pair!(Logs, log_dir, log_trash),
    ]
}

/// Refuses a record that could delete something other than the app's own wiped data.
fn validate(config: &Config, pairs: &[Pair<'_>; 5]) -> Result<(), RecoveryError> {
    let paths: HashSet<&Path> = pairs
        .iter()
        .flat_map(|pair| [pair.wiped, pair.trash])
        .collect();
    let sound = paths.len() == pairs.len().saturating_mul(2)
        && pairs.iter().all(sibling)
        && pairs
            .iter()
            .all(|pair| !holds_kept(config, pair.wiped) && !holds_kept(config, pair.trash));
    if sound {
        Ok(())
    } else {
        Err(RecoveryError::InputOutput)
    }
}

/// An absolute root with a parent and a name, whose trash has the same parent.
fn sibling(pair: &Pair<'_>) -> bool {
    pair.wiped.is_absolute()
        && pair.wiped.file_name().is_some()
        && pair.trash.file_name().is_some()
        && pair.wiped.parent().is_some()
        && pair.wiped.parent() == pair.trash.parent()
}

/// Whether `path` is, or contains, a location the wipe keeps.
fn holds_kept(config: &Config, path: &Path) -> bool {
    config.bootstrap_dir.as_path().starts_with(path)
        || config.settings_file.as_path().starts_with(path)
}

/// Whether the file holds a marker. An unreadable or newer file holds none for recovery: it is
/// never rewritten, and the bootstrap entry reports it.
fn has_marker(file: &BootstrapFile) -> bool {
    file.read().is_ok_and(|state| state.marker.is_some())
}

/// What a run works over.
struct Plan<'run> {
    config: &'run Config,
    pairs: &'run [Pair<'run>; 5],
    file: &'run BootstrapFile,
    operations: &'run dyn Operations,
}

/// Runs the three steps; `Some(step)` when an injected stop ended the run.
fn complete(plan: &Plan<'_>) -> Result<Option<Step>, RecoveryError> {
    if let Some(step) = wipe_all(plan)? {
        return Ok(Some(step));
    }
    clear_secrets(plan.config)?;
    if halts(plan, Step::SecretsCleared) {
        return Ok(Some(Step::SecretsCleared));
    }
    switch(plan)?;
    Ok(halts(plan, Step::FileWritten).then_some(Step::FileWritten))
}

fn halts(plan: &Plan<'_>, step: Step) -> bool {
    plan.operations.after(step) == Flow::Halt
}

/// Moves each root in turn; stops at the first stop or failure.
fn wipe_all(plan: &Plan<'_>) -> Result<Option<Step>, RecoveryError> {
    plan.pairs
        .iter()
        .map(|pair| wipe_one(plan, pair))
        .find_map(Result::transpose)
        .transpose()
}

fn wipe_one(plan: &Plan<'_>, pair: &Pair<'_>) -> Result<Option<Step>, RecoveryError> {
    wipe(plan.operations, pair.wiped, pair.trash).map_err(|error| cause(&error))?;
    let step = Step::Moved(pair.root);
    Ok(halts(plan, step).then_some(step))
}

/// Clears the tokens and the cookies; the protected settings are another owner and stay.
fn clear_secrets(config: &Config) -> Result<(), RecoveryError> {
    config
        .secret_store
        .clear_owner(Owner::Session)
        .map_err(|_| RecoveryError::SecretStoreUnavailable)
}

/// The last write: the URL, the marker, the landing and the shell field in one rewrite, under
/// the lock of the `bootstrap` module. "Clear session pending" is not touched. A rewrite that
/// replaced the file but could not confirm it durable stands: a rerun after a power loss
/// repeats steps that are all done.
fn switch(plan: &Plan<'_>) -> Result<(), RecoveryError> {
    plan.operations
        .before_switch()
        .map_err(|error| cause(&error))?;
    plan.file
        .update(adopt)
        .or_else(settled)
        .map_err(|_| RecoveryError::InputOutput)
}

/// A rewrite that replaced the file without confirming it durable is a rewrite that happened.
const fn settled(error: UpdateError) -> Result<(), UpdateError> {
    match error {
        UpdateError::NotDurable => Ok(()),
        other => Err(other),
    }
}

fn adopt(state: &mut State) -> Keep<()> {
    match state.marker.take() {
        None => Keep::Unchanged(()),
        Some(marker) => {
            state.server = Some(marker.server);
            state.landing = marker.landing.into();
            state.shell_cleanup = ShellCleanup::Pending;
            Keep::Changed(())
        }
    }
}

fn cause(error: &IoError) -> RecoveryError {
    if error.kind() == ErrorKind::StorageFull {
        RecoveryError::StorageFull
    } else {
        RecoveryError::InputOutput
    }
}

/// Moves `wiped` to `trash` and syncs the parent. A missing root is done. A rename that fails
/// (a trash that cannot be cleared, a filesystem that refuses) deletes in place instead.
fn wipe(operations: &dyn Operations, wiped: &Path, trash: &Path) -> IoResult<()> {
    if !present(wiped)? {
        return Ok(());
    }
    if present(trash)? {
        // Left by an interrupted wipe. A failure here shows up as a failed rename below.
        drop(operations.remove_tree(trash));
    }
    if operations.rename(wiped, trash).is_err() {
        operations.remove_tree(wiped)?;
    }
    wiped
        .parent()
        .map_or(Ok(()), |parent| operations.sync_directory(parent))
}

/// Whether anything is at `path`, a symlink included and not followed.
fn present(path: &Path) -> IoResult<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Starts the sweep of the trash directories. It never fails recovery: what it leaves, the
/// next start sweeps.
fn sweep(pairs: &[Pair<'_>; 5], operations: &Arc<dyn Operations>) -> Sweep {
    let trashes: Vec<PathBuf> = pairs.iter().map(|pair| pair.trash.to_path_buf()).collect();
    let operations = Arc::clone(operations);
    let handle = std::thread::Builder::new()
        .name("recovery-sweep".to_owned())
        .spawn(move || sweep_all(&trashes, operations.as_ref()))
        .ok();
    Sweep(handle)
}

fn sweep_all(trashes: &[PathBuf], operations: &dyn Operations) {
    for trash in trashes {
        sweep_one(operations, trash);
    }
}

fn sweep_one(operations: &dyn Operations, trash: &Path) {
    operations
        .remove_tree(trash)
        .map_err(|error| unswept(error.kind()))
        .unwrap_or_default();
}

fn unswept(kind: ErrorKind) {
    tracing::warn!(?kind, "a trash directory could not be swept");
}

/// Deletes the tree at `path`. A symlink is unlinked and never entered; a missing path is done;
/// a directory without owner permissions is opened up and the step tried once more.
fn remove_tree(path: &Path) -> IoResult<()> {
    let kind = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata.file_type(),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !kind.is_dir() {
        return remove_entry(path, Kind::File);
    }
    for entry in read_entries(path)? {
        remove_tree(&entry?.path())?;
    }
    remove_entry(path, Kind::Directory)
}

fn read_entries(dir: &Path) -> IoResult<std::fs::ReadDir> {
    match std::fs::read_dir(dir) {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            open_up(dir)?;
            std::fs::read_dir(dir)
        }
        other => other,
    }
}

/// What a removal takes out.
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// A file or a symlink.
    File,
    /// An empty directory.
    Directory,
}

impl Kind {
    fn remove(self, path: &Path) -> IoResult<()> {
        match self {
            Self::File => std::fs::remove_file(path),
            Self::Directory => std::fs::remove_dir(path),
        }
    }
}

/// Runs one removal of `path`; on a refusal, opens up the parent directory and tries again.
fn remove_entry(path: &Path, kind: Kind) -> IoResult<()> {
    match kind.remove(path) {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            path.parent().map_or(Ok(()), open_up)?;
            kind.remove(path)
        }
        other => other,
    }
}

/// Gives the owner read, write and search on a directory. The wipe removes data of the app's
/// own home, so a read-only directory is the app's mistake to undo, not a reason to keep data.
#[cfg(unix)]
fn open_up(dir: &Path) -> IoResult<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn open_up(_dir: &Path) -> IoResult<()> {
    Ok(())
}

/// The "shell clean-up pending" value and the command that clears it (#552, #573).
///
/// The value is read once, after recovery, and held for the process; the acknowledge changes
/// the file only (case (d) of #551).
#[derive(Debug, Clone)]
pub struct Cleanup {
    file: BootstrapFile,
    pending: ShellCleanup,
}

/// Why the acknowledge could not be saved. The file is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AcknowledgeError {
    /// The rewrite of the bootstrap file failed.
    #[error("could not save")]
    CouldNotSave,
}

impl Cleanup {
    /// Reads the field from `file`. A file that cannot be read gives no pending clean-up: the
    /// bootstrap entry fails the start before anything asks.
    #[must_use]
    pub fn read(file: BootstrapFile) -> Self {
        let pending = file
            .read()
            .map_or(ShellCleanup::None, |state| state.shell_cleanup);
        Self { file, pending }
    }

    /// Whether the shell still has to clean up after a server change.
    #[must_use]
    pub const fn pending(&self) -> ShellCleanup {
        self.pending
    }

    /// One atomic rewrite clears the "shell clean-up pending" and the landing fields and
    /// nothing else. It changes no value held in memory. A rewrite that replaced the file but
    /// could not confirm it durable counts as done: the clean-up it ends is safe to repeat.
    ///
    /// # Errors
    ///
    /// [`AcknowledgeError`]; both fields are then still set.
    pub fn acknowledge(&self) -> Result<(), AcknowledgeError> {
        self.file
            .acknowledge()
            .or_else(settled)
            .map_err(|_| AcknowledgeError::CouldNotSave)
    }
}
