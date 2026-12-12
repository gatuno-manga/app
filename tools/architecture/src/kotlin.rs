//! The Kotlin directory check: every Rust feature crate has a Kotlin module.
//! A Kotlin module with no Rust crate passes (`welcome`, `library`).

use std::path::Path;

use crate::report::Violation;
use crate::table::{FEATURE_PARENT, Table, Tier};

/// A Rust feature crate has no directory under `android-native/features/`.
pub const KOTLIN_MODULE_MISSING: &str = "kotlin-module-missing";

/// The directory of the Kotlin feature modules, relative to the root.
pub const MODULE_PARENT: &str = "android-native/features";

/// Reports each feature crate of `table` whose Kotlin module is missing under
/// `root`.
#[must_use]
pub fn check(root: &Path, table: &Table) -> Vec<Violation> {
    table
        .in_tier(Tier::Feature)
        .into_iter()
        .filter(|row| row.dir.parent() == Some(Path::new(FEATURE_PARENT)))
        .filter(|row| !root.join(MODULE_PARENT).join(row.dir_name()).is_dir())
        .map(|row| {
            let message = format!(
                "{} has no Kotlin module {MODULE_PARENT}/{}",
                row.package,
                row.dir_name()
            );
            Violation::new(KOTLIN_MODULE_MISSING, &row.dir, 1).explained(&message)
        })
        .collect()
}
