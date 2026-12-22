//! `tests/fixtures/clean/` is a complete mini workspace that passes. Every other
//! fixture is an overlay: its files replace or add to those of `clean`, so a
//! fixture holds only what makes it break one rule. Files carry a `.txt` suffix
//! so that no arch-lint glob, cargo or rustfmt reaches them; the tests copy
//! `clean` and then the overlay into a temporary directory, drop the suffix,
//! write the generated `arch-lint.toml` unless the overlay brings its own, and
//! run the checks.

use std::error::Error;
use std::path::Path;

use gatuno_architecture::{CONFIG_FILE, Report, Table, check, write};
use tempfile::TempDir;
use walkdir::{DirEntry, WalkDir};

type TestResult = Result<(), Box<dyn Error>>;

fn run_fixture(name: &str) -> Result<Report, Box<dyn Error>> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = TempDir::new()?;
    copy_fixture(&manifest_dir.join("tests/fixtures/clean"), workspace.path())?;
    if name != "clean" {
        copy_fixture(
            &manifest_dir.join("tests/fixtures").join(name),
            workspace.path(),
        )?;
    }
    if !workspace.path().join(CONFIG_FILE).exists() {
        write(workspace.path())?;
    }
    Ok(check(workspace.path())?)
}

fn copy_fixture(source: &Path, target_root: &Path) -> TestResult {
    let entries = WalkDir::new(source)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    for entry in entries.iter().filter(|entry| entry.file_type().is_file()) {
        copy_without_suffix(entry, source, target_root)?;
    }
    Ok(())
}

fn copy_without_suffix(entry: &DirEntry, source: &Path, target_root: &Path) -> TestResult {
    let relative = entry.path().strip_prefix(source)?;
    let target = target_root.join(relative.with_extension(""));
    std::fs::create_dir_all(target.parent().unwrap_or(target_root))?;
    std::fs::copy(entry.path(), target)?;
    Ok(())
}

fn assert_reports(name: &str, rule: &str) -> TestResult {
    let report = run_fixture(name)?;
    if report.contains(rule) {
        return Ok(());
    }
    Err(format!("fixture {name} must report {rule}:\n{report}").into())
}

fn assert_clean(report: &Report) -> TestResult {
    if report.is_clean() {
        return Ok(());
    }
    Err(report.to_string().into())
}

#[test]
fn clean_fixture_has_no_violations() -> TestResult {
    assert_clean(&run_fixture("clean")?)
}

#[test]
fn domain_importing_adapters_is_reported() -> TestResult {
    assert_reports("layer_domain_imports_adapters", "domain-is-innermost")
}

#[test]
fn application_importing_adapters_is_reported() -> TestResult {
    assert_reports(
        "layer_application_imports_adapters",
        "application-before-adapters",
    )
}

#[test]
fn domain_third_party_import_is_reported() -> TestResult {
    assert_reports("domain_third_party", "home-domain-layer-imports")
}

#[test]
fn domain_layer_importing_an_unlisted_domain_crate_is_reported() -> TestResult {
    assert_reports(
        "domain_layer_imports_unlisted_domain_crate",
        "content-domain-layer-imports",
    )
}

#[test]
fn domain_layer_importing_a_capability_is_reported() -> TestResult {
    assert_reports(
        "domain_layer_imports_capability",
        "home-capabilities-only-in-adapters",
    )
}

#[test]
fn application_layer_importing_a_capability_is_reported() -> TestResult {
    assert_reports(
        "application_layer_imports_capability",
        "home-capabilities-only-in-adapters",
    )
}

#[test]
fn testkit_import_in_src_is_reported() -> TestResult {
    assert_reports("testkit_import_in_src", "testkit-only-in-tests")
}

#[test]
fn core_third_party_import_is_reported() -> TestResult {
    assert_reports("core_third_party", "core-imports-std-only")
}

#[test]
fn cross_slice_use_is_reported() -> TestResult {
    assert_reports("cross_slice_use", "slice-browse-is-isolated")
}

#[test]
fn higher_tier_dependency_is_reported() -> TestResult {
    assert_reports("manifest_higher_tier", "higher-tier-dependency")
}

#[test]
fn higher_tier_build_dependency_is_reported() -> TestResult {
    assert_reports("manifest_higher_tier_build", "higher-tier-dependency")
}

#[test]
fn higher_tier_dev_dependency_is_reported() -> TestResult {
    assert_reports("manifest_higher_tier_dev", "higher-tier-dependency")
}

#[test]
fn unlisted_same_tier_dependency_is_reported() -> TestResult {
    assert_reports("manifest_same_tier_unlisted", "same-tier-dependency")
}

#[test]
fn unlisted_same_tier_dev_dependency_is_reported() -> TestResult {
    assert_reports("manifest_same_tier_unlisted_dev", "same-tier-dependency")
}

#[test]
fn feature_depending_on_a_feature_is_reported() -> TestResult {
    assert_reports("manifest_feature_depends_on_feature", "slice-dependency")
}

#[test]
fn non_ffi_crate_depending_on_a_feature_is_reported() -> TestResult {
    assert_reports("manifest_core_depends_on_slice", "slice-dependency")
}

#[test]
fn crate_depending_on_ffi_is_reported() -> TestResult {
    assert_reports("manifest_ffi_dependency", "ffi-dependency")
}

#[test]
fn ffi_missing_a_feature_is_reported() -> TestResult {
    assert_reports("manifest_ffi_missing_slice", "ffi-missing-slice")
}

#[test]
fn app_crate_listing_testkit_is_reported() -> TestResult {
    assert_reports("manifest_tool_in_app_crate", "tool-dependency")
}

#[test]
fn app_crate_listing_another_tool_is_reported() -> TestResult {
    assert_reports("manifest_tool_in_app_crate_other", "tool-dependency")
}

#[test]
fn dev_dependency_on_a_tool_other_than_testkit_is_reported() -> TestResult {
    assert_reports("manifest_tool_in_dev_other", "tool-dependency")
}

#[test]
fn testkit_depending_on_ffi_is_reported() -> TestResult {
    assert_reports("manifest_testkit_above_ffi", "tool-dependency")
}

#[test]
fn tool_crate_depending_on_a_workspace_crate_is_reported() -> TestResult {
    assert_reports("manifest_tool_depends_on_workspace", "tool-dependency")
}

#[test]
fn tool_crate_other_than_testkit_depending_on_architecture_is_reported() -> TestResult {
    assert_reports("manifest_tool_depends_on_architecture", "tool-dependency")
}

#[test]
fn test_support_in_dependencies_is_reported() -> TestResult {
    assert_reports(
        "manifest_test_support_in_dependencies",
        "test-support-dependency",
    )
}

#[test]
fn test_support_on_itself_in_dependencies_is_reported() -> TestResult {
    assert_reports(
        "manifest_test_support_self_in_dependencies",
        "test-support-dependency",
    )
}

#[test]
fn test_support_dev_dependency_on_a_higher_tier_is_reported() -> TestResult {
    assert_reports(
        "manifest_higher_tier_test_support_dev",
        "higher-tier-dependency",
    )
}

#[test]
fn workspace_crate_missing_from_the_table_is_reported() -> TestResult {
    assert_reports("table_missing_crate", "table-missing-crate")
}

#[test]
fn table_row_without_a_crate_is_reported() -> TestResult {
    assert_reports("table_orphan_row", "table-orphan-row")
}

#[test]
fn feature_without_a_kotlin_module_is_reported() -> TestResult {
    assert_reports("kotlin_module_missing", "kotlin-module-missing")
}

#[test]
fn stale_generated_file_is_reported() -> TestResult {
    assert_reports("generated_drift", "arch-lint-generated-drift")
}

#[test]
fn real_workspace_is_clean() -> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_clean(&check(&root)?)
}

/// The prose table of "Tiers and crates" and `architecture.toml` name the same
/// crates with the same tiers.
#[test]
fn design_document_table_matches_architecture_toml() -> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let table = Table::load(&root)?;
    let document = std::fs::read_to_string(root.join("docs/architecture/README.md"))?;
    let mut documented = documented_crates(&document);
    let mut listed: Vec<(String, String)> = table
        .crates()
        .iter()
        .map(|row| (row.package.clone(), row.tier.name().to_owned()))
        .collect();
    documented.sort();
    listed.sort();
    if documented == listed {
        return Ok(());
    }
    Err(format!("README table {documented:?} differs from architecture.toml {listed:?}").into())
}

/// The (package, tier) pairs of the first table under "## Tiers and crates":
/// the backticked packages of the Crate column, with the Tier column.
fn documented_crates(document: &str) -> Vec<(String, String)> {
    let section = document
        .split("\n## Tiers and crates")
        .nth(1)
        .and_then(|rest| rest.split("\nNotes on the table").next())
        .unwrap_or_default();
    let rows = section.lines().filter(|line| line.starts_with("| "));
    rows.flat_map(packages_of_row).collect()
}

fn packages_of_row(line: &str) -> Vec<(String, String)> {
    let cells: Vec<&str> = line.split('|').map(str::trim).collect();
    let tier = cells.get(1).copied().unwrap_or_default();
    let names = cells.get(2).copied().unwrap_or_default();
    names
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|name| name.starts_with("gatuno-") || *name == "uniffi-bindgen")
        .map(|name| (name.to_owned(), tier.to_owned()))
        .collect()
}
