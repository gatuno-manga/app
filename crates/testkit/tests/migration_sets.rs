//! Migration sets declare the tier and `after` names the crate table says (#634).

use std::error::Error;
use std::path::{Path, PathBuf};

use gatuno_store::fixture::{MARKS, NOTES};
use gatuno_store::{MigrationSet, Migrations, Tier};
use gatuno_testkit::check_sets_against_table;

type TestResult = Result<(), Box<dyn Error>>;

/// A table with a row for each fixture set: notes is a domain, marks a feature after nothing.
const TABLE: &str = r#"
[[crate]]
package = "fixture-notes"
dir = "crates/domains/notes"
tier = "domain"
edges = []

[[crate]]
package = "fixture-marks"
dir = "crates/features/marks"
tier = "feature"
edges = ["fixture-more"]

[[crate]]
package = "fixture-more"
dir = "crates/features/more"
tier = "feature"
edges = []
"#;

const NO_STEPS: &[gatuno_store::Migration] = &[];

fn workspace(table: &str) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let root = tempfile::TempDir::new()?;
    std::fs::write(root.path().join("architecture.toml"), table)?;
    Ok(root)
}

fn rules(sets: &[MigrationSet]) -> Result<Vec<String>, Box<dyn Error>> {
    let root = workspace(TABLE)?;
    let found = check_sets_against_table(root.path(), sets)?;
    Ok(found.iter().map(ToString::to_string).collect())
}

fn clean(found: &[String]) -> TestResult {
    if found.is_empty() {
        return Ok(());
    }
    Err(format!("{found:?}").into())
}

fn mentions(found: &[String], rule: &str) -> TestResult {
    let tag = format!("[{rule}]");
    if found.iter().any(|line| line.contains(&tag)) {
        return Ok(());
    }
    Err(format!("no {rule} in {found:?}").into())
}

const fn marks(tier: Tier, after: &'static [&'static str]) -> MigrationSet {
    MigrationSet::new(MARKS, tier, NO_STEPS).after_sets(after)
}

#[test]
fn matching_sets_are_clean() -> TestResult {
    let sets = [
        MigrationSet::new(NOTES, Tier::Domain, NO_STEPS),
        MigrationSet::new("fixture-more", Tier::Feature, NO_STEPS),
        marks(Tier::Feature, &["fixture-more"]),
    ];
    clean(&rules(&sets)?)
}

#[test]
fn a_different_tier_is_reported() -> TestResult {
    let found = rules(&[marks(Tier::Domain, &["fixture-more"])])?;
    mentions(&found, "migration-set-tier")
}

#[test]
fn different_after_names_are_reported() -> TestResult {
    let more = MigrationSet::new("fixture-more", Tier::Feature, NO_STEPS);
    let found = rules(&[more, marks(Tier::Feature, &[])])?;
    mentions(&found, "migration-set-edges")
}

#[test]
fn a_set_without_a_row_is_reported() -> TestResult {
    let found = rules(&[MigrationSet::new("fixture-ghost", Tier::Domain, NO_STEPS)])?;
    mentions(&found, "migration-set-unknown-crate")
}

#[test]
fn a_missing_table_is_an_error() -> TestResult {
    let root = tempfile::TempDir::new()?;
    check_sets_against_table(root.path(), &[])
        .err()
        .ok_or("a missing table was accepted")?;
    Ok(())
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The sets of the app, one entry per crate that owns tables. A crate that adds a
/// `Migrations` impl adds `<Crate>::set` here, so the real table covers it.
const REGISTERED: &[fn() -> MigrationSet] =
    &[gatuno_images::Images::set, gatuno_account::Account::set];

#[test]
fn every_registered_set_matches_architecture_toml() -> TestResult {
    let sets: Vec<MigrationSet> = REGISTERED.iter().map(|set| set()).collect();
    let found = check_sets_against_table(&repository_root(), &sets)?;
    clean(&found.iter().map(ToString::to_string).collect::<Vec<_>>())
}
