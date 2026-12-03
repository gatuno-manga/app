//! Manifest rules: only `ffi` depends on feature crates, and it depends on
//! every one of them; no other crate, feature crates included, does.

use std::path::{Path, PathBuf};

use toml::{Table, Value};
use walkdir::WalkDir;

use crate::error::CheckError;
use crate::report::Violation;

/// Rule name reported when a crate other than `ffi` depends on a feature crate.
pub const SLICE_DEPENDENCY: &str = "slice-dependency";
/// Rule name reported when `ffi` does not depend on a feature crate.
pub const FFI_MISSING_SLICE: &str = "ffi-missing-slice";

const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];
const FFI_MANIFEST: &str = "crates/ffi/Cargo.toml";

struct Manifest {
    path: PathBuf,
    table: Table,
}

impl Manifest {
    fn package(&self) -> Option<&str> {
        self.table
            .get("package")
            .and_then(Value::as_table)
            .and_then(|package| package.get("name"))
            .and_then(Value::as_str)
    }

    fn dependencies(&self) -> Vec<String> {
        let targets = self
            .table
            .get("target")
            .and_then(Value::as_table)
            .into_iter()
            .flat_map(Table::values)
            .filter_map(Value::as_table);
        let scoped = targets.flat_map(names_in_every_table);
        names_in_every_table(&self.table).chain(scoped).collect()
    }
}

/// Checks every manifest under `crates/` of the workspace at `root`.
///
/// # Errors
///
/// Returns [`CheckError`] when a manifest cannot be read or parsed, or when
/// `crates/ffi/Cargo.toml` is missing.
pub fn check(root: &Path) -> Result<Vec<Violation>, CheckError> {
    let manifests = load(root)?;
    let ffi_path = Path::new(FFI_MANIFEST);
    let ffi = manifests
        .iter()
        .find(|manifest| manifest.path == ffi_path)
        .ok_or_else(|| CheckError::Read {
            path: root.join(ffi_path),
            source: std::io::ErrorKind::NotFound.into(),
        })?;
    let names: Vec<&str> = manifests
        .iter()
        .filter(|manifest| is_slice(manifest))
        .filter_map(Manifest::package)
        .collect();
    let mut found = missing_slices(ffi, &names);
    for manifest in manifests
        .iter()
        .filter(|manifest| manifest.path != ffi_path)
    {
        found.extend(slice_edges(manifest, &names));
    }
    Ok(found)
}

fn load(root: &Path) -> Result<Vec<Manifest>, CheckError> {
    let walker = WalkDir::new(root.join("crates")).sort_by_file_name();
    let entries = walker
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| CheckError::Read {
            path: error.path().map(Path::to_path_buf).unwrap_or_default(),
            source: error.into(),
        })?;
    entries
        .iter()
        .filter(|entry| entry.file_name() == "Cargo.toml")
        .map(|entry| read(root, entry.path()))
        .collect()
}

fn read(root: &Path, path: &Path) -> Result<Manifest, CheckError> {
    let text = std::fs::read_to_string(path).map_err(|source| CheckError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let relative = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    match text.parse::<Table>() {
        Ok(table) => Ok(Manifest {
            path: relative,
            table,
        }),
        Err(source) => Err(CheckError::Manifest {
            path: relative,
            source,
        }),
    }
}

fn is_slice(manifest: &Manifest) -> bool {
    manifest.path.starts_with("crates/features")
}

/// Edges from a crate other than `ffi` to a feature crate: a feature crate
/// may not depend on another one, and no other crate may depend on one.
fn slice_edges(manifest: &Manifest, slices: &[&str]) -> Vec<Violation> {
    let mut edges: Vec<String> = manifest
        .dependencies()
        .into_iter()
        .filter(|dependency| slices.contains(&dependency.as_str()))
        .collect();
    edges.sort();
    edges.dedup();
    edges
        .iter()
        .map(|dependency| {
            let message = format!("depends on feature crate {dependency}; only ffi may");
            Violation::new(SLICE_DEPENDENCY, &manifest.path, 1).explained(&message)
        })
        .collect()
}

fn missing_slices(ffi: &Manifest, slices: &[&str]) -> Vec<Violation> {
    let dependencies = ffi.dependencies();
    slices
        .iter()
        .filter(|slice| !dependencies.iter().any(|dependency| dependency == *slice))
        .map(|slice| {
            let message = format!("ffi must depend on feature crate {slice}");
            Violation::new(FFI_MISSING_SLICE, &ffi.path, 1).explained(&message)
        })
        .collect()
}

fn names_in_every_table(section: &Table) -> impl Iterator<Item = String> + '_ {
    DEPENDENCY_TABLES.iter().flat_map(|kind| {
        section
            .get(*kind)
            .and_then(Value::as_table)
            .into_iter()
            .flat_map(Table::iter)
            .map(|(key, value)| renamed_package(value).unwrap_or(key).to_owned())
    })
}

fn renamed_package(value: &Value) -> Option<&str> {
    value
        .as_table()
        .and_then(|details| details.get("package"))
        .and_then(Value::as_str)
}
