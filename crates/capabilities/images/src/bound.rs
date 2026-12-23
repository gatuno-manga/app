//! How many bytes the unpinned files of a store may have together.

use std::path::Path;
#[cfg(feature = "test-support")]
use std::sync::Arc;
#[cfg(feature = "test-support")]
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fs::statvfs;

/// The share of the free space a store may take: one tenth. An integer divisor, because the
/// workspace lints forbid float arithmetic.
const FREE_SPACE_DIVISOR: u64 = 10;

/// The bound of a store, asked again at each eviction.
#[derive(Debug, Clone)]
pub enum Bound {
    /// The same bytes whatever the device holds.
    Fixed(u64),
    /// The smaller of `ceiling` and one tenth of the free space of the store's filesystem.
    TenthOfFree {
        /// The most bytes, however much space is free.
        ceiling: u64,
        /// Where the free space comes from.
        free: FreeSpace,
    },
}

/// Where the free space of a filesystem comes from.
#[derive(Debug, Clone)]
pub enum FreeSpace {
    /// The filesystem of the store's directory says.
    Filesystem,
    /// A test says, and may change it between two writes, so it need not fill a disk.
    #[cfg(feature = "test-support")]
    Known(Arc<AtomicU64>),
}

impl Bound {
    /// The bound now, for the store in `directory`. When the filesystem does not say how much
    /// is free, the ceiling alone bounds the store.
    #[must_use]
    pub fn bytes(&self, directory: &Path) -> u64 {
        match self {
            Self::Fixed(bytes) => *bytes,
            Self::TenthOfFree { ceiling, free } => free
                .of(directory)
                .map_or(*ceiling, |bytes| tenth(bytes).min(*ceiling)),
        }
    }
}

impl FreeSpace {
    fn of(&self, directory: &Path) -> Option<u64> {
        match self {
            Self::Filesystem => free_bytes(directory),
            #[cfg(feature = "test-support")]
            Self::Known(bytes) => Some(bytes.load(Ordering::SeqCst)),
        }
    }
}

/// One tenth of `bytes`, rounded down.
const fn tenth(bytes: u64) -> u64 {
    bytes.saturating_div(FREE_SPACE_DIVISOR)
}

/// The bytes an unprivileged process may still write on the filesystem of `directory`.
fn free_bytes(directory: &Path) -> Option<u64> {
    let found = statvfs(directory)
        .inspect_err(|cause| tracing::warn!(%cause, "free space not read"))
        .ok()?;
    Some(found.f_bavail.saturating_mul(found.f_frsize))
}
