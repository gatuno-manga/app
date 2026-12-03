//! Manifest rules: no feature crate depends on another, and only `ffi`
//! depends on every feature crate.

use std::path::{Path, PathBuf};

use toml::{Table, Value};
use walkdir::WalkDir;

use crate::error::CheckError;
use crate::report::Violation;

/// Rule name reported when a feature crate depends on another one.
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
/// Returns [`CheckError`] when a manifest cannot be read or parsed.
pub fn check(root: &Path) -> Result<Vec<Violation>, CheckError> {
    let manifests = load(root)?;
    let slices: Vec<(&Manifest, &str)> = manifests
        .iter()
        .filter(|manifest| is_slice(manifest))
        .filter_map(|manifest| manifest.package().map(|name| (manifest, name)))
        .collect();
    let names: Vec<&str> = slices.iter().map(|(_, name)| *name).collect();
    let mut found: Vec<Violation> = slices
        .iter()
        .flat_map(|(manifest, name)| slice_edges(manifest, name, &names))
        .collect();
    found.extend(
        manifests
            .iter()
            .filter(|manifest| manifest.path == Path::new(FFI_MANIFEST))
            .flat_map(|manifest| missing_slices(manifest, &names)),
    );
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

fn slice_edges(manifest: &Manifest, name: &str, slices: &[&str]) -> Vec<Violation> {
    manifest
        .dependencies()
        .iter()
        .filter(|dependency| dependency.as_str() != name && slices.contains(&dependency.as_str()))
        .map(|_| Violation::new(SLICE_DEPENDENCY, &manifest.path, 1))
        .collect()
}

fn missing_slices(ffi: &Manifest, slices: &[&str]) -> Vec<Violation> {
    let dependencies = ffi.dependencies();
    slices
        .iter()
        .filter(|slice| !dependencies.iter().any(|dependency| dependency == *slice))
        .map(|_| Violation::new(FFI_MISSING_SLICE, &ffi.path, 1))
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
