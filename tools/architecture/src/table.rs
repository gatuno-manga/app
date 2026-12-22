//! The crate table: `architecture.toml`, the one place that lists every
//! workspace crate with its tier and its same-tier edges.

use std::path::{Path, PathBuf};

use self::reader::parse_table;

use crate::error::CheckError;

/// The table file, relative to the workspace root.
pub const TABLE_FILE: &str = "architecture.toml";

/// The package of the test fixtures and fakes, the one tool crate any crate may
/// list in `[dev-dependencies]`.
pub const TESTKIT: &str = "gatuno-testkit";

/// The package of this check, the one tool crate the testkit may depend on, so that
/// it can compare migration sets with the table (#634).
pub const ARCHITECTURE: &str = "gatuno-architecture";

/// The package of the bindings crate, the only one that depends on every
/// feature crate.
pub const FFI: &str = "gatuno-ffi";

/// Where the feature crates live; each needs a Kotlin module of the same name.
pub const FEATURE_PARENT: &str = "crates/features";

/// A layer of the app, lowest first, or the `tool` tier outside the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// Ids, primitives and error codes; std only.
    Core,
    /// A port or a service on the outside world.
    Capability,
    /// A body of rules several features share.
    Domain,
    /// Screen-level use cases.
    Feature,
    /// Destinations, guards, global state.
    App,
    /// Bindings only.
    Ffi,
    /// Test fixtures, the binding generator and this check; not part of the app.
    Tool,
}

impl Tier {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "core" => Some(Self::Core),
            "capability" => Some(Self::Capability),
            "domain" => Some(Self::Domain),
            "feature" => Some(Self::Feature),
            "app" => Some(Self::App),
            "ffi" => Some(Self::Ffi),
            "tool" => Some(Self::Tool),
            _ => None,
        }
    }

    /// The name the table and the design document use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Capability => "capability",
            Self::Domain => "domain",
            Self::Feature => "feature",
            Self::App => "app",
            Self::Ffi => "ffi",
            Self::Tool => "tool",
        }
    }
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    /// The package name, `gatuno-<name>`.
    pub package: String,
    /// The directory, relative to the workspace root.
    pub dir: PathBuf,
    /// The tier.
    pub tier: Tier,
    /// Packages of the same tier this crate may depend on.
    pub edges: Vec<String>,
}

impl Crate {
    /// The name the crate has in a `use` path.
    #[must_use]
    pub fn module(&self) -> String {
        self.package.replace('-', "_")
    }

    /// The last component of the directory.
    #[must_use]
    pub fn dir_name(&self) -> String {
        self.dir
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The directory with `/` separators, as a glob needs it.
    #[must_use]
    pub fn dir_text(&self) -> String {
        self.dir.to_string_lossy().replace('\\', "/")
    }
}

/// Every crate of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    crates: Vec<Crate>,
}

impl Table {
    /// Reads `architecture.toml` under `root`.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError`] when the file cannot be read or is not a valid
    /// table.
    pub fn load(root: &Path) -> Result<Self, CheckError> {
        let path = root.join(TABLE_FILE);
        let text = std::fs::read_to_string(&path).map_err(|source| CheckError::Read {
            path: path.clone(),
            source,
        })?;
        Self::parse(&text).map_err(|reason| CheckError::Table { reason })
    }

    /// Parses the text of a table file.
    ///
    /// # Errors
    ///
    /// Returns the reason when the text is not a valid table.
    pub fn parse(text: &str) -> Result<Self, String> {
        let crates = parse_table(text)?;
        validate(&crates)?;
        Ok(Self { crates })
    }

    /// The rows in file order.
    #[must_use]
    pub fn crates(&self) -> &[Crate] {
        &self.crates
    }

    /// The row of the package named `package`.
    #[must_use]
    pub fn get(&self, package: &str) -> Option<&Crate> {
        self.crates.iter().find(|row| row.package == package)
    }

    /// The rows of one tier, sorted by package name.
    #[must_use]
    pub fn in_tier(&self, tier: Tier) -> Vec<&Crate> {
        let mut rows: Vec<&Crate> = self.crates.iter().filter(|row| row.tier == tier).collect();
        rows.sort_by(|left, right| left.package.cmp(&right.package));
        rows
    }
}

fn validate(rows: &[Crate]) -> Result<(), String> {
    for (index, row) in rows.iter().enumerate() {
        unique(rows, index, row)?;
        edges_valid(rows, row)?;
    }
    Ok(())
}

fn unique(rows: &[Crate], index: usize, row: &Crate) -> Result<(), String> {
    let later = rows.iter().skip(index.saturating_add(1));
    let repeated = later
        .into_iter()
        .any(|other| other.package == row.package || other.dir == row.dir);
    (!repeated)
        .then_some(())
        .ok_or_else(|| format!("{} is listed twice", row.package))
}

fn edges_valid(rows: &[Crate], row: &Crate) -> Result<(), String> {
    row.edges
        .iter()
        .try_for_each(|edge| edge_valid(rows, row, edge))
}

fn edge_valid(rows: &[Crate], row: &Crate, edge: &str) -> Result<(), String> {
    let target = rows
        .iter()
        .find(|other| other.package == edge)
        .ok_or_else(|| format!("{} lists unknown edge {edge}", row.package))?;
    (target.tier == row.tier)
        .then_some(())
        .ok_or_else(|| format!("{} lists {edge}, which is not of its tier", row.package))
}

/// Reads the `[[crate]]` rows from the parsed TOML.
mod reader {
    use std::path::PathBuf;

    use toml::{Table as TomlTable, Value};

    use super::{Crate, Tier};

    pub(super) fn parse_table(text: &str) -> Result<Vec<Crate>, String> {
        let root = text
            .parse::<TomlTable>()
            .map_err(|error| error.to_string())?;
        let rows = root
            .get("crate")
            .and_then(Value::as_array)
            .ok_or("no [[crate]] row")?;
        rows.iter().map(row).collect()
    }

    fn row(value: &Value) -> Result<Crate, String> {
        let table = value.as_table().ok_or("a crate row is not a table")?;
        let package = text(table, "package")?;
        let tier_name = text(table, "tier")?;
        let tier = Tier::parse(&tier_name)
            .ok_or_else(|| format!("{package} has unknown tier {tier_name}"))?;
        let edges = table
            .get("edges")
            .map(|edges| strings(edges, &package))
            .transpose()?
            .unwrap_or_default();
        Ok(Crate {
            dir: PathBuf::from(text(table, "dir")?),
            package,
            tier,
            edges,
        })
    }

    fn text(table: &TomlTable, key: &str) -> Result<String, String> {
        table
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("a crate row has no `{key}` string"))
    }

    fn strings(value: &Value, package: &str) -> Result<Vec<String>, String> {
        let items = value
            .as_array()
            .ok_or_else(|| format!("{package}: edges is not an array"))?;
        items
            .iter()
            .map(|entry| string_of(entry, package))
            .collect()
    }

    fn string_of(entry: &Value, package: &str) -> Result<String, String> {
        entry
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{package}: an edge is not a string"))
    }
}
