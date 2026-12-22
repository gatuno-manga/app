//! Migration sets, judged against the crate table.
//!
//! `gatuno-store` orders the migration sets by the tier and the `after` names each set
//! declares (#373). A set that declares another tier or other edges than its crate has in
//! the table would migrate in the wrong order unnoticed, so the declarations are compared
//! with the table (#634). The tool depends on no workspace crate: the caller turns each of
//! its sets into a [`DeclaredSet`].

use std::path::Path;

use crate::report::Violation;
use crate::table::{TABLE_FILE, Table, Tier};

/// A set names no crate of the table.
pub const MIGRATION_SET_UNKNOWN_CRATE: &str = "migration-set-unknown-crate";
/// A set declares another tier than its crate has in the table.
pub const MIGRATION_SET_TIER: &str = "migration-set-tier";
/// A set declares other `after` names than its crate's same-tier edges in the table.
pub const MIGRATION_SET_EDGES: &str = "migration-set-edges";

/// What a migration set declares about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredSet {
    /// The set name: the package of the owning crate.
    pub name: String,
    /// The tier the set declares.
    pub tier: Tier,
    /// The same-tier sets the set declares to run after.
    pub after: Vec<String>,
}

/// Compares every declared set with its row in `table`.
#[must_use]
pub fn check_sets(table: &Table, sets: &[DeclaredSet]) -> Vec<Violation> {
    sets.iter().flat_map(|set| check_set(table, set)).collect()
}

fn check_set(table: &Table, set: &DeclaredSet) -> Vec<Violation> {
    let Some(row) = table.get(&set.name) else {
        let message = format!("migration set {} names no crate of the table", set.name);
        return vec![violation(MIGRATION_SET_UNKNOWN_CRATE, &message)];
    };
    let mut found = Vec::new();
    if row.tier != set.tier {
        let message = format!(
            "migration set {} declares tier {}, the table says {}",
            set.name,
            set.tier.name(),
            row.tier.name()
        );
        found.push(violation(MIGRATION_SET_TIER, &message));
    }
    if sorted(&set.after) != sorted(&row.edges) {
        let message = format!(
            "migration set {} runs after {:?}, the table lists the edges {:?}",
            set.name, set.after, row.edges
        );
        found.push(violation(MIGRATION_SET_EDGES, &message));
    }
    found
}

fn sorted(names: &[String]) -> Vec<&str> {
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn violation(rule: &str, message: &str) -> Violation {
    Violation::new(rule, Path::new(TABLE_FILE), 1).explained(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"
[[crate]]
package = "gatuno-core"
dir = "crates/core"
tier = "core"
edges = []

[[crate]]
package = "gatuno-preferences"
dir = "crates/domains/preferences"
tier = "domain"
edges = []

[[crate]]
package = "gatuno-content"
dir = "crates/domains/content"
tier = "domain"
edges = ["gatuno-preferences"]
"#;

    fn table() -> Table {
        Table::parse(TABLE).expect("the fixture table is valid")
    }

    fn set(name: &str, tier: Tier, after: &[&str]) -> DeclaredSet {
        DeclaredSet {
            name: name.to_owned(),
            tier,
            after: after.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    fn rules(sets: &[DeclaredSet]) -> Vec<String> {
        let report = crate::Report::new(check_sets(&table(), sets));
        [
            MIGRATION_SET_UNKNOWN_CRATE,
            MIGRATION_SET_TIER,
            MIGRATION_SET_EDGES,
        ]
        .into_iter()
        .filter(|rule| report.contains(rule))
        .map(str::to_owned)
        .collect()
    }

    #[test]
    fn matching_sets_are_clean() {
        let sets = [
            set("gatuno-preferences", Tier::Domain, &[]),
            set("gatuno-content", Tier::Domain, &["gatuno-preferences"]),
        ];
        assert!(rules(&sets).is_empty());
    }

    #[test]
    fn edge_order_does_not_matter() {
        assert!(rules(&[set("gatuno-preferences", Tier::Domain, &[])]).is_empty());
    }

    #[test]
    fn a_tier_that_differs_is_reported() {
        let sets = [set("gatuno-preferences", Tier::Feature, &[])];
        assert_eq!(rules(&sets), [MIGRATION_SET_TIER]);
    }

    #[test]
    fn a_missing_edge_is_reported() {
        let sets = [set("gatuno-content", Tier::Domain, &[])];
        assert_eq!(rules(&sets), [MIGRATION_SET_EDGES]);
    }

    #[test]
    fn an_extra_edge_is_reported() {
        let sets = [set("gatuno-preferences", Tier::Domain, &["gatuno-content"])];
        assert_eq!(rules(&sets), [MIGRATION_SET_EDGES]);
    }

    #[test]
    fn a_wrong_edge_name_is_reported() {
        let sets = [set("gatuno-content", Tier::Domain, &["gatuno-core"])];
        assert_eq!(rules(&sets), [MIGRATION_SET_EDGES]);
    }

    #[test]
    fn a_tier_and_an_edge_mismatch_are_both_reported() {
        let sets = [set("gatuno-content", Tier::App, &[])];
        assert_eq!(rules(&sets), [MIGRATION_SET_TIER, MIGRATION_SET_EDGES]);
    }

    #[test]
    fn a_set_without_a_crate_is_reported() {
        let sets = [set("fixture-notes", Tier::Domain, &[])];
        assert_eq!(rules(&sets), [MIGRATION_SET_UNKNOWN_CRATE]);
    }
}
