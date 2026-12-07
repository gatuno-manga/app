//! Each fixture is a mini workspace under `tests/fixtures/<name>/`. Its files
//! carry a `.txt` suffix so that no arch-lint glob, cargo or rustfmt reaches
//! them; the tests copy a fixture into a temporary directory, drop the suffix
//! and run the checks with the real `arch-lint.toml`.

use std::error::Error;
use std::path::Path;

use gatuno_architecture::{CONFIG_FILE, Report, check};
use tempfile::TempDir;
use walkdir::{DirEntry, WalkDir};

type TestResult = Result<(), Box<dyn Error>>;

fn run_fixture(name: &str) -> Result<Report, Box<dyn Error>> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = manifest_dir.join("tests/fixtures").join(name);
    let workspace = TempDir::new()?;
    let entries = WalkDir::new(&source)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    for entry in entries.iter().filter(|entry| entry.file_type().is_file()) {
        copy_without_suffix(entry, &source, workspace.path())?;
    }
    let config = manifest_dir.join("../..").join(CONFIG_FILE);
    std::fs::copy(config, workspace.path().join(CONFIG_FILE))?;
    Ok(check(workspace.path())?)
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
    assert_reports("domain_third_party", "domain-imports-core-and-std-only")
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
fn slice_depending_on_another_slice_is_reported() -> TestResult {
    assert_reports("manifest_slice_dependency", "slice-dependency")
}

#[test]
fn non_slice_crate_depending_on_a_slice_is_reported() -> TestResult {
    assert_reports("manifest_core_depends_on_slice", "slice-dependency")
}

#[test]
fn ffi_missing_a_slice_is_reported() -> TestResult {
    assert_reports("manifest_ffi_missing_slice", "ffi-missing-slice")
}

#[test]
fn real_workspace_is_clean() -> TestResult {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_clean(&check(&root)?)
}
