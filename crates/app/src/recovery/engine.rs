//! The engine of startup recovery: the steps, the validation of the config record and the
//! whole-directory wipe, over file operations a test can fail or stop (#552).
//!
//! Public only with the `test-support` feature; [`super::run`] is the one entry of a release.

use std::collections::HashSet;
use std::fmt;
use std::io::{Error as IoError, ErrorKind, Result as IoResult};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use gatuno_session::Owner;

use super::{RecoveryError, settled};
use crate::bootstrap::{BootstrapFile, Keep, ShellCleanup, State};
use crate::config::Config;

/// The deepest directory nesting the delete enters.
const MAX_DEPTH: usize = 256;

/// Declares an item that is `pub` with the `test-support` feature and `pub(crate)` without it, so
/// a release build has no public seam. The `pub(super)` side is as wide as the one caller.
#[cfg(feature = "test-support")]
macro_rules! seam {
    ($(#[$meta:meta])* $kind:ident $($rest:tt)+) => {
        $(#[$meta])* pub $kind $($rest)+
    };
}

#[cfg(not(feature = "test-support"))]
macro_rules! seam {
    ($(#[$meta:meta])* $kind:ident $($rest:tt)+) => {
        $(#[$meta])* pub(super) $kind $($rest)+
    };
}

seam! {
    /// A wiped root.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Root {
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
}

seam! {
    /// A step of recovery, named for the stop hook of [`Operations`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        /// A root has been renamed to its trash (or deleted in place) and its parent is not
        /// synced yet.
        Renamed(Root),
        /// A root has been moved to its trash, or was missing, and its parent is synced.
        Moved(Root),
        /// The session secrets have been cleared.
        SecretsCleared,
        /// The bootstrap file has been rewritten.
        FileWritten,
    }
}

seam! {
    /// What [`Operations::after`] decides.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Flow {
        /// Go on with the next step.
        Continue,
        /// Stop here, as a killed process would.
        Halt,
    }
}

seam! {
    /// The file operations of the wipe, so a test can fail one or stop between steps.
    trait Operations: Send + Sync + fmt::Debug {
        /// Renames `source` to `target`.
        ///
        /// # Errors
        ///
        /// The I/O error of the rename.
        fn rename(&self, source: &Path, target: &Path) -> IoResult<()>;

        /// Deletes the tree at `path`, never following a symlink or crossing a filesystem. A
        /// missing path is done.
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
}

seam! {
    /// The real operations on the filesystem.
    #[derive(Debug, Clone, Copy)]
    struct Real;
}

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

seam! {
    /// How a run ended.
    #[derive(Debug)]
    #[cfg_attr(
        not(feature = "test-support"),
        expect(dead_code, reason = "only a test reads the outcome")
    )]
    enum Outcome {
        /// Recovery finished; the handle is the background sweep of the trash, which recovery
        /// never waits for and a test does.
        Finished(Option<JoinHandle<()>>),
        /// An injected stop ended the run after this step.
        Halted(Step),
    }
}

seam! {
    /// Runs recovery over the given operations.
    ///
    /// # Errors
    ///
    /// [`RecoveryError`] when a step could not finish.
    fn run_with(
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

/// Refuses a record that could delete something other than the app's own wiped data: the app
/// home layout, spelled out in the module documentation.
fn validate(config: &Config, pairs: &[Pair<'_>; 5]) -> Result<(), RecoveryError> {
    let sound = home_of(config).is_some_and(|home| {
        every_path(config, pairs).iter().all(|path| plain(path))
            && under_home(config, pairs, home)
            && distinct(pairs)
            && keeps_kept(config, pairs, home)
            && real_directory(home)
    });
    if sound {
        Ok(())
    } else {
        Err(RecoveryError::InputOutput)
    }
}

/// The parent of the store directory, which must not be the filesystem root.
fn home_of(config: &Config) -> Option<&Path> {
    config
        .store_dir
        .as_path()
        .parent()
        .filter(|home| home.parent().is_some())
}

fn every_path<'config>(config: &'config Config, pairs: &[Pair<'config>; 5]) -> Vec<&'config Path> {
    let mut paths: Vec<&Path> = pairs
        .iter()
        .flat_map(|pair| [pair.wiped, pair.trash])
        .collect();
    paths.push(config.bootstrap_dir.as_path());
    paths.push(config.settings_file.as_path());
    paths
}

/// Absolute, with no `.`, `..` or empty component, so no path leaves its parent lexically.
fn plain(path: &Path) -> bool {
    path.is_absolute()
        && path.components().all(|part| {
            matches!(
                part,
                Component::RootDir | Component::Prefix(_) | Component::Normal(_)
            )
        })
}

/// Every root and trash is a direct child of the home, and the kept locations lie inside it.
fn under_home(config: &Config, pairs: &[Pair<'_>; 5], home: &Path) -> bool {
    let inside = |path: &Path| path.starts_with(home) && path != home;
    pairs
        .iter()
        .all(|pair| pair.wiped.parent() == Some(home) && pair.trash.parent() == Some(home))
        && inside(config.bootstrap_dir.as_path())
        && inside(config.settings_file.as_path())
}

/// Ten different paths: a root is never another root or a trash.
fn distinct(pairs: &[Pair<'_>; 5]) -> bool {
    let paths: HashSet<&Path> = pairs
        .iter()
        .flat_map(|pair| [pair.wiped, pair.trash])
        .collect();
    paths.len() == pairs.len().saturating_mul(2)
}

/// Neither kept location is, or lies inside, a root or a trash.
fn keeps_kept(config: &Config, pairs: &[Pair<'_>; 5], home: &Path) -> bool {
    let kept = [
        config.bootstrap_dir.as_path(),
        config.settings_file.as_path(),
    ];
    pairs.iter().all(|pair| {
        kept.iter()
            .all(|path| !path.starts_with(pair.wiped) && !path.starts_with(pair.trash))
    }) && kept.iter().all(|path| path.starts_with(home))
}

/// The home is a directory itself, not a link to one or a file. A home that does not exist
/// yet is a fresh install: nothing is there to wipe and the first bootstrap write creates it.
fn real_directory(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => meta.file_type().is_dir(),
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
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

/// One root: the move, then the sync of its parent. The sync runs also when the root is already
/// gone, because the run that moved it may have died before the sync.
fn wipe_one(plan: &Plan<'_>, pair: &Pair<'_>) -> Result<Option<Step>, RecoveryError> {
    move_to_trash(plan.operations, pair.wiped, pair.trash).map_err(|error| cause(&error))?;
    let renamed = Step::Renamed(pair.root);
    if halts(plan, renamed) {
        return Ok(Some(renamed));
    }
    sync_parent(plan.operations, pair.wiped).map_err(|error| cause(&error))?;
    let moved = Step::Moved(pair.root);
    Ok(halts(plan, moved).then_some(moved))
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

/// Moves `wiped` to `trash`. A missing root is done. A rename that fails (a trash that cannot
/// be cleared, a filesystem that refuses) deletes in place instead.
fn move_to_trash(operations: &dyn Operations, wiped: &Path, trash: &Path) -> IoResult<()> {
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
    Ok(())
}

fn sync_parent(operations: &dyn Operations, wiped: &Path) -> IoResult<()> {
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
fn sweep(pairs: &[Pair<'_>; 5], operations: &Arc<dyn Operations>) -> Option<JoinHandle<()>> {
    let trashes: Vec<PathBuf> = pairs.iter().map(|pair| pair.trash.to_path_buf()).collect();
    let operations = Arc::clone(operations);
    std::thread::Builder::new()
        .name("recovery-sweep".to_owned())
        .spawn(move || sweep_all(&trashes, operations.as_ref()))
        .ok()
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
/// the delete stays on the filesystem of `path` and enters at most [`MAX_DEPTH`] directories.
///
/// A refusal for want of owner permission opens up the directory being emptied, which is inside
/// the tree, and tries once more. The parent of `path` is never changed.
fn remove_tree(path: &Path) -> IoResult<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !meta.file_type().is_dir() {
        return std::fs::remove_file(path);
    }
    empty(
        path,
        Tree {
            device: device_of(&meta),
            depth: 0,
        },
    )?;
    std::fs::remove_dir(path)
}

/// Where a delete is: the filesystem it started on and how deep it is.
#[derive(Debug, Clone, Copy)]
struct Tree {
    device: u64,
    depth: usize,
}

/// Removes everything inside `dir`, a real directory of the tree.
fn empty(dir: &Path, tree: Tree) -> IoResult<()> {
    if tree.depth >= MAX_DEPTH {
        return Err(ErrorKind::InvalidInput.into());
    }
    for entry in read_entries(dir)? {
        remove_child(dir, &entry?.path(), tree)?;
    }
    Ok(())
}

fn remove_child(dir: &Path, path: &Path, tree: Tree) -> IoResult<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.file_type().is_dir() {
        return inside(dir, || std::fs::remove_file(path));
    }
    if device_of(&meta) != tree.device {
        return Err(ErrorKind::CrossesDevices.into());
    }
    let deeper = Tree {
        depth: tree.depth.saturating_add(1),
        ..tree
    };
    empty(path, deeper)?;
    inside(dir, || std::fs::remove_dir(path))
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

/// Runs a removal of an entry of `dir`; on a refusal, opens up `dir` and tries again.
fn inside(dir: &Path, remove: impl Fn() -> IoResult<()>) -> IoResult<()> {
    match remove() {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            open_up(dir)?;
            remove()
        }
        other => other,
    }
}

#[cfg(unix)]
fn device_of(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(meta)
}

#[cfg(not(unix))]
fn device_of(_meta: &std::fs::Metadata) -> u64 {
    0
}

/// Adds owner read, write and search to a directory of the tree, keeping the other bits. A
/// path that is not a real directory (a symlink, say) is refused, never followed.
#[cfg(unix)]
fn open_up(dir: &Path) -> IoResult<()> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mode = meta.permissions().mode() | 0o700;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn open_up(_dir: &Path) -> IoResult<()> {
    Ok(())
}
