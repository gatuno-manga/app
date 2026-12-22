//! Manifest rules, judged against the crate table.
//!
//! The tier order, the same-tier edges, the tool tier, the feature and `ffi`
//! rules, and `test-support` outside `[dev-dependencies]`. A crate set that
//! differs from the table is reported too.

use std::path::{Path, PathBuf};

use toml::{Table as TomlTable, Value};

use crate::error::CheckError;
use crate::report::Violation;
use crate::table::{ARCHITECTURE, Crate, FFI, TABLE_FILE, TESTKIT, Table, Tier};

/// A workspace crate has no row in the table.
pub const TABLE_MISSING_CRATE: &str = "table-missing-crate";
/// A table row names no workspace crate.
pub const TABLE_ORPHAN_ROW: &str = "table-orphan-row";
/// A crate depends on a higher tier.
pub const HIGHER_TIER_DEPENDENCY: &str = "higher-tier-dependency";
/// A crate depends on a same-tier crate its row does not list.
pub const SAME_TIER_DEPENDENCY: &str = "same-tier-dependency";
/// A crate other than `ffi` depends on a feature crate.
pub const SLICE_DEPENDENCY: &str = "slice-dependency";
/// A crate other than `ffi` depends on `ffi`.
pub const FFI_DEPENDENCY: &str = "ffi-dependency";
/// A tool crate is listed where it may not be, or a tool crate depends on
/// what it may not.
pub const TOOL_DEPENDENCY: &str = "tool-dependency";
/// A crate of the app tiers enables `test-support` outside `[dev-dependencies]`.
pub const TEST_SUPPORT_DEPENDENCY: &str = "test-support-dependency";
/// `ffi` does not depend on a feature crate.
pub const FFI_MISSING_SLICE: &str = "ffi-missing-slice";

const TEST_SUPPORT: &str = "test-support";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Build,
    Dev,
}

const KINDS: [(&str, Kind); 3] = [
    ("dependencies", Kind::Normal),
    ("build-dependencies", Kind::Build),
    ("dev-dependencies", Kind::Dev),
];

struct Dependency {
    package: String,
    kind: Kind,
    features: Vec<String>,
}

struct Manifest {
    path: PathBuf,
    table: TomlTable,
}

struct Context<'table> {
    manifest: &'table Manifest,
    row: &'table Crate,
    table: &'table Table,
}

/// Checks the workspace at `root` against `table`.
///
/// # Errors
///
/// Returns [`CheckError`] when the root manifest or a member manifest cannot be
/// read or parsed.
pub fn check(root: &Path, table: &Table) -> Result<Vec<Violation>, CheckError> {
    let manifests = load(root)?;
    let mut found = missing_from_table(&manifests, table);
    found.extend(orphan_rows(&manifests, table));
    for manifest in &manifests {
        found.extend(rules_for(manifest, table));
    }
    found.extend(ffi_missing_slices(&manifests, table));
    Ok(found)
}

fn package_of(manifest: &Manifest) -> Option<&str> {
    manifest
        .table
        .get("package")
        .and_then(Value::as_table)
        .and_then(|package| package.get("name"))
        .and_then(Value::as_str)
}

fn dir_of(manifest: &Manifest) -> PathBuf {
    manifest
        .path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

fn row_of<'table>(manifest: &Manifest, table: &'table Table) -> Option<&'table Crate> {
    package_of(manifest)
        .and_then(|package| table.get(package))
        .filter(|row| row.dir == dir_of(manifest))
}

fn load(root: &Path) -> Result<Vec<Manifest>, CheckError> {
    let workspace = read(root, Path::new("Cargo.toml"))?;
    let members = workspace
        .table
        .get("workspace")
        .and_then(Value::as_table)
        .and_then(|section| section.get("members"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    members
        .map(|member| read(root, &Path::new(member).join("Cargo.toml")))
        .collect()
}

fn read(root: &Path, relative: &Path) -> Result<Manifest, CheckError> {
    let path = root.join(relative);
    let text = std::fs::read_to_string(&path).map_err(|source| CheckError::Read {
        path: path.clone(),
        source,
    })?;
    match text.parse::<TomlTable>() {
        Ok(table) => Ok(Manifest {
            path: relative.to_path_buf(),
            table,
        }),
        Err(source) => Err(CheckError::Manifest {
            path: relative.to_path_buf(),
            source,
        }),
    }
}

fn violation(rule: &str, path: &Path, message: &str) -> Violation {
    Violation::new(rule, path, 1).explained(message)
}

fn missing_from_table(manifests: &[Manifest], table: &Table) -> Vec<Violation> {
    let unlisted = manifests
        .iter()
        .filter(|manifest| row_of(manifest, table).is_none());
    unlisted
        .map(|manifest| {
            let package = package_of(manifest).unwrap_or("a crate without a name");
            let message = format!("{package} has no row in {TABLE_FILE}");
            violation(TABLE_MISSING_CRATE, &manifest.path, &message)
        })
        .collect()
}

fn orphan_rows(manifests: &[Manifest], table: &Table) -> Vec<Violation> {
    let orphans = table
        .crates()
        .iter()
        .filter(|row| !has_member(manifests, row));
    orphans
        .map(|row| {
            let message = format!(
                "{} is not a workspace member at {}",
                row.package,
                row.dir_text()
            );
            violation(TABLE_ORPHAN_ROW, Path::new(TABLE_FILE), &message)
        })
        .collect()
}

fn has_member(manifests: &[Manifest], row: &Crate) -> bool {
    manifests
        .iter()
        .any(|manifest| package_of(manifest) == Some(&row.package) && dir_of(manifest) == row.dir)
}

fn rules_for(manifest: &Manifest, table: &Table) -> Vec<Violation> {
    let Some(row) = row_of(manifest, table) else {
        return Vec::new();
    };
    let ctx = Context {
        manifest,
        row,
        table,
    };
    let mut found: Vec<Violation> = all_dependencies(&manifest.table)
        .iter()
        .flat_map(|dependency| dependency_violations(&ctx, dependency))
        .collect();
    found.sort();
    found.dedup();
    found
}

fn dependency_violations(ctx: &Context<'_>, dependency: &Dependency) -> Vec<Violation> {
    let mut found = Vec::new();
    found.extend(test_support_violation(ctx, dependency));
    found.extend(tier_violation(ctx, dependency));
    found
}

fn test_support_violation(ctx: &Context<'_>, dependency: &Dependency) -> Option<Violation> {
    let enables = dependency
        .features
        .iter()
        .any(|feature| feature == TEST_SUPPORT);
    let outside = dependency.kind != Kind::Dev && ctx.row.tier != Tier::Tool;
    (enables && outside).then(|| {
        let message = format!(
            "{} enables {TEST_SUPPORT} of {} outside [dev-dependencies]",
            ctx.row.package, dependency.package
        );
        violation(TEST_SUPPORT_DEPENDENCY, &ctx.manifest.path, &message)
    })
}

fn tier_violation(ctx: &Context<'_>, dependency: &Dependency) -> Option<Violation> {
    let target = ctx.table.get(&dependency.package)?;
    let rule = judge(ctx.row, target, dependency.kind)?;
    let message = format!("{} may not depend on {}", ctx.row.package, target.package);
    Some(violation(rule, &ctx.manifest.path, &message))
}

/// The rule a dependency of `source` on `target` breaks, if any.
fn judge(source: &Crate, target: &Crate, kind: Kind) -> Option<&'static str> {
    let itself = source.package == target.package;
    let testkit_in_tests = target.package == TESTKIT && kind == Kind::Dev;
    if itself || testkit_in_tests {
        return None;
    }
    if source.tier == Tier::Tool {
        return from_tool(source, target);
    }
    from_app_tiers(source, target)
}

fn from_tool(source: &Crate, target: &Crate) -> Option<&'static str> {
    let testkit = source.package == TESTKIT;
    let allowed = testkit && (target.tier < Tier::Ffi || target.package == ARCHITECTURE);
    (!allowed).then_some(TOOL_DEPENDENCY)
}

fn from_app_tiers(source: &Crate, target: &Crate) -> Option<&'static str> {
    match target.tier {
        Tier::Tool => Some(TOOL_DEPENDENCY),
        Tier::Ffi => Some(FFI_DEPENDENCY),
        Tier::Feature if source.package != FFI => Some(SLICE_DEPENDENCY),
        _ => by_tier_order(source, target),
    }
}

fn by_tier_order(source: &Crate, target: &Crate) -> Option<&'static str> {
    if target.tier > source.tier {
        return Some(HIGHER_TIER_DEPENDENCY);
    }
    let unlisted = !source.edges.contains(&target.package);
    (target.tier == source.tier && unlisted).then_some(SAME_TIER_DEPENDENCY)
}

fn ffi_missing_slices(manifests: &[Manifest], table: &Table) -> Vec<Violation> {
    let Some(ffi) = manifests
        .iter()
        .find(|manifest| package_of(manifest) == Some(FFI))
    else {
        return Vec::new();
    };
    let listed = all_dependencies(&ffi.table);
    let missing = table
        .in_tier(Tier::Feature)
        .into_iter()
        .filter(|slice| !depends_on(&listed, &slice.package));
    missing
        .map(|slice| {
            let message = format!("ffi must depend on feature crate {}", slice.package);
            violation(FFI_MISSING_SLICE, &ffi.path, &message)
        })
        .collect()
}

fn depends_on(listed: &[Dependency], package: &str) -> bool {
    listed
        .iter()
        .any(|dependency| dependency.package == package && dependency.kind == Kind::Normal)
}

fn all_dependencies(table: &TomlTable) -> Vec<Dependency> {
    let targets = table
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(TomlTable::values)
        .filter_map(Value::as_table);
    let scoped: Vec<Dependency> = targets.flat_map(dependencies_in).collect();
    let mut found = dependencies_in(table);
    found.extend(scoped);
    found
}

fn dependencies_in(section: &TomlTable) -> Vec<Dependency> {
    KINDS
        .into_iter()
        .flat_map(|(name, kind)| entries(section, name, kind))
        .collect()
}

fn entries(section: &TomlTable, name: &str, kind: Kind) -> Vec<Dependency> {
    let table = section.get(name).and_then(Value::as_table);
    table
        .into_iter()
        .flat_map(TomlTable::iter)
        .map(|(key, value)| dependency(key, value, kind))
        .collect()
}

fn dependency(key: &str, value: &Value, kind: Kind) -> Dependency {
    Dependency {
        package: renamed_package(value).unwrap_or(key).to_owned(),
        kind,
        features: features_of(value),
    }
}

fn renamed_package(value: &Value) -> Option<&str> {
    value
        .as_table()
        .and_then(|details| details.get("package"))
        .and_then(Value::as_str)
}

fn features_of(value: &Value) -> Vec<String> {
    value
        .as_table()
        .and_then(|details| details.get("features"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}
