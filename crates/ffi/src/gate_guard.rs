//! Every exported method passes the gate (#380): it calls `gate.run(`, `gate.enter(` or
//! `gate.subscribe(`, or is named in [`EXEMPT`].

#![cfg(test)]

use std::fs::{read_dir, read_to_string};
use std::path::Path;

/// The exports that never refuse, by file and method: values the shell reads or supplies while
/// the app shows a blocking screen, the log export, and the probes of the test build.
const EXEMPT: &[(&str, &str)] = &[
    // The accessors of `Core`, declared by the `accessors!` macro.
    ("core_object.rs", "$field"),
    ("core_object.rs", "app"),
    ("core_object.rs", "new"),
    ("core_object.rs", "version"),
    ("core_object.rs", "probe_panic"),
    ("core_object.rs", "probe_echo_user_id"),
    ("core_object.rs", "probe_fail_with"),
    ("device.rs", "set_lifecycle"),
    ("device.rs", "set_network"),
    ("device.rs", "set_can_authenticate"),
    ("device.rs", "probe_lifecycle"),
    ("device.rs", "probe_network"),
    ("device.rs", "probe_can_authenticate"),
    ("logging.rs", "log_files"),
    // Leaving a subscription is never refused: it only releases what the subscriber holds.
    ("stream.rs", "cancel"),
];

const EXPORT: &str = "#[uniffi::export";
const GATES: [&str; 4] = [
    "gate.run(",
    "gate.run_cancellable(",
    "gate.enter(",
    "gate.subscribe(",
];

/// The brace depth after `letter`.
fn depth_after(depth: usize, letter: char) -> usize {
    match letter {
        '{' => depth.saturating_add(1),
        '}' => depth.saturating_sub(1),
        _ => depth,
    }
}

/// The text from the start of `source` to the brace that closes its first one.
#[expect(
    clippy::redundant_pub_crate,
    reason = "shared by the other guards; the module is private"
)]
pub(crate) fn block(source: &str) -> &str {
    let mut depth = 0_usize;
    let end = source.char_indices().find(|(_, letter)| {
        depth = depth_after(depth, *letter);
        *letter == '}' && depth == 0
    });
    end.and_then(|(position, _)| source.get(..=position))
        .unwrap_or(source)
}

/// What follows the attributes and comments at the start of `source`.
fn item_after_attribute(source: &str) -> &str {
    let rest = source.trim_start();
    let skipped = rest.starts_with('#') || rest.starts_with("//");
    match rest.split_once('\n') {
        Some((_, tail)) if skipped => item_after_attribute(tail),
        _ => rest,
    }
}

/// The name of the function a line declares, when it declares one.
#[expect(
    clippy::redundant_pub_crate,
    reason = "shared by the other guards; the module is private"
)]
pub(crate) fn declared(line: &str) -> Option<&str> {
    let (before, after) = line.trim_start().split_once("fn ")?;
    let only_qualifiers = before
        .split_whitespace()
        .all(|word| ["pub", "async", "const"].contains(&word));
    only_qualifiers.then(|| after.split(['(', '<']).next().unwrap_or(after))
}

/// Pairs a line with where it starts.
fn advance<'line>(offset: &mut usize, line: &'line str) -> (usize, &'line str) {
    let start = *offset;
    *offset = offset.saturating_add(line.len());
    (start, line)
}

/// Whether the method declared at `start` neither passes the gate nor is exempt.
fn skips_gate(method: (&str, &str), exported: &str, start: usize) -> bool {
    let body = block(exported.get(start..).unwrap_or(""));
    !GATES.iter().any(|gate| body.contains(gate)) && !EXEMPT.contains(&method)
}

/// The methods of an exported block that skip the gate.
fn unguarded_in(file: &str, exported: &str) -> Vec<String> {
    let mut offset = 0_usize;
    exported
        .split_inclusive('\n')
        .map(|line| advance(&mut offset, line))
        .filter_map(|(start, line)| declared(line).map(|name| (start, name)))
        .filter(|(start, name)| skips_gate((file, name), exported, *start))
        .map(|(_, name)| format!("{file}: {name}"))
        .collect()
}

/// The unguarded methods of the item under the attribute at `position`. A trait is a port that
/// Kotlin implements, not a command.
fn unguarded_at(file: &str, source: &str, position: usize) -> Vec<String> {
    let before = source.get(..position).unwrap_or("");
    let own_line = before.rsplit('\n').next().unwrap_or("").trim().is_empty();
    let item = item_after_attribute(source.get(position..).unwrap_or(""));
    if own_line && !item.starts_with("pub trait") {
        return unguarded_in(file, block(item));
    }
    Vec::new()
}

/// The unguarded exports of one file.
fn unguarded(file: &str, source: &str) -> Vec<String> {
    source
        .match_indices(EXPORT)
        .flat_map(|(position, _)| unguarded_at(file, source, position))
        .collect()
}

#[test]
fn every_exported_method_passes_the_gate() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files: Vec<_> = read_dir(sources)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .filter(|path| !path.ends_with("gate_guard.rs"))
        .collect();
    assert!(files.len() > 1, "the scan found no sources: {files:?}");
    let found: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            unguarded(&name, &read_to_string(path).unwrap())
        })
        .collect();
    assert!(found.is_empty(), "exports that skip the gate: {found:?}");
}

#[test]
fn a_command_that_runs_through_the_gate_passes() {
    let source = "#[uniffi::export]\nimpl Home {\n    pub async fn load(&self) -> Result<(), ErrorCode> {\n        self.gate.run(async { Ok(()) }).await\n    }\n    pub fn read(&self) -> Result<(), ErrorCode> {\n        self.gate.enter()\n    }\n}\n";
    assert!(unguarded("home.rs", source).is_empty());
}

/// The red fixture: the check must fail on a command that skips the gate.
#[test]
fn a_command_that_skips_the_gate_fails() {
    let source = "#[uniffi::export]\nimpl Home {\n    pub fn load(&self) {}\n    pub fn other(&self) {\n        self.gate.enter();\n    }\n}\n#[uniffi::export]\npub fn free() {}\n";
    assert_eq!(
        unguarded("home.rs", source),
        ["home.rs: load", "home.rs: free"]
    );
}

#[test]
fn a_port_trait_is_not_a_command() {
    let source = "#[uniffi::export(with_foreign)]\npub trait Port {\n    fn read(&self);\n}\n";
    assert!(unguarded("home.rs", source).is_empty());
}
