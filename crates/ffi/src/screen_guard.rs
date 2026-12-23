//! The main-thread contract of a screen object (#694, from #587): Kotlin creates the object and
//! reads its first state on the main thread, during composition, so the method that creates it
//! and `state()` return at once and read only memory. A first state that needs I/O is a loading
//! variant of the feature's own state, loaded by a task the object spawns on the runtime of
//! `Core` (`Gate::runtime`) and published through the stream.
//!
//! A screen object is a type whose name ends in `Screen`. Its creating method is a synchronous
//! function that returns `Arc<...Screen>` (on `Core` or on another object) or `Arc<Self>` from an
//! `impl ...Screen`; the other member checked is `state`. Each must not call something that
//! blocks or reads a store: the check removes what a `spawn(` call holds, because that runs on
//! another thread, and fails on a call of [`FORBIDDEN`] in the rest of the body. A member
//! that needs one anyway is named in [`REVIEWED`] with the reason.

#![cfg(test)]

use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

use crate::constructor_guard::impl_type;
use crate::gate_guard::{block, declared};

/// What blocks or reaches a store, a file or the network. A screen object that needs one loads
/// it in a spawned task.
const FORBIDDEN: &[&str] = &[
    ".block_on(",
    "block_in_place",
    ".blocking_",
    ".lock(",
    ".recv(",
    "sleep(",
    "fs::",
    "File::",
    "read_to_string",
    "std::net",
    "reqwest",
    "store",
    "Store",
    "http",
    "Http",
    "client",
    "Client",
];

/// The members allowed to call something of [`FORBIDDEN`], by file and member, each with why.
const REVIEWED: &[(&str, &str, &str)] = &[];

/// The depth after `letter`, which counts the parentheses.
fn depth_after(depth: usize, letter: char) -> usize {
    match letter {
        '(' => depth.saturating_add(1),
        ')' => depth.saturating_sub(1),
        _ => depth,
    }
}

/// Where the parenthesis `tail` is inside of closes.
fn closing(tail: &str) -> &str {
    let mut depth = 1_usize;
    let end = tail.char_indices().find(|(_, letter)| {
        depth = depth_after(depth, *letter);
        depth == 0
    });
    end.map_or("", |(position, _)| tail.get(position..).unwrap_or(""))
}

/// `source` without the arguments of its `spawn(` calls.
fn without_spawned(source: &str) -> String {
    let mut kept = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("spawn(") {
        let open = start.saturating_add("spawn(".len());
        kept.push_str(rest.get(..open).unwrap_or(""));
        rest = closing(rest.get(open..).unwrap_or(""));
    }
    kept.push_str(rest);
    kept
}

/// `body` without its comment lines, so prose never counts.
fn code(body: &str) -> String {
    body.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The signature that starts at `start`: up to the brace that opens the body.
fn signature(source: &str, start: usize) -> &str {
    let text = source.get(start..).unwrap_or("");
    text.split('{').next().unwrap_or(text)
}

/// Whether the function with this `signature` in an `impl` of `owner` creates a screen object.
fn creates_a_screen(signature: &str, owner: Option<&str>) -> bool {
    let returns = signature.rsplit("->").next().unwrap_or("");
    let in_screen = owner.is_some_and(|name| name.ends_with("Screen"));
    signature.contains("->")
        && (returns.contains("Screen>") || (in_screen && returns.contains("Arc<Self>")))
}

/// What of [`FORBIDDEN`] the body that starts at `start` calls outside a spawned task.
fn forbidden_in(source: &str, start: usize) -> Vec<&'static str> {
    let body = without_spawned(&code(block(source.get(start..).unwrap_or(""))));
    FORBIDDEN
        .iter()
        .copied()
        .filter(|token| body.contains(token))
        .collect()
}

/// Whether the function `name` with this `signature` runs on the main thread: it is `state` of a
/// screen object or creates one, and is not async.
fn on_main_thread(signature: &str, name: &str, owner: Option<&str>) -> bool {
    let state = name == "state" && owner.is_some_and(|owner| owner.ends_with("Screen"));
    !signature.contains("async fn") && (state || creates_a_screen(signature, owner))
}

/// Where each line starts.
fn line_starts(lines: &[&str]) -> Vec<usize> {
    let mut offset = 0_usize;
    lines
        .iter()
        .map(|line| {
            let start = offset;
            offset = offset.saturating_add(line.len());
            start
        })
        .collect()
}

/// The type of the `impl` the line `number` is inside of.
fn owner_of<'source>(lines: &[&'source str], number: usize) -> Option<&'source str> {
    let before = lines.iter().take(number).rev();
    before.into_iter().find_map(|line| impl_type(line))
}

/// Whether the member `name` of `file` is named in [`REVIEWED`].
fn is_reviewed(file: &str, name: &str) -> bool {
    REVIEWED
        .iter()
        .any(|(path, member, _)| *path == file && *member == name)
}

/// The members of `source` that run on the main thread and call something of [`FORBIDDEN`].
fn blocking_in(file: &str, source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let starts = line_starts(&lines);
    lines
        .iter()
        .enumerate()
        .filter_map(|(number, line)| Some((number, declared(line)?, *starts.get(number)?)))
        .filter(|(_, name, _)| !is_reviewed(file, name))
        .filter_map(|(number, name, start)| {
            let owner = owner_of(&lines, number);
            let used = forbidden_in(source, start);
            let flagged = on_main_thread(signature(source, start), name, owner) && !used.is_empty();
            flagged.then(|| format!("{file}: {name} calls {used:?}"))
        })
        .collect()
}

fn rust_files(directory: &Path) -> Vec<PathBuf> {
    read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .filter(|path| !path.ends_with("screen_guard.rs"))
        .collect()
}

#[test]
fn a_screen_member_on_the_main_thread_reads_only_memory() {
    let files = rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(files.len() > 1, "the scan found no sources: {files:?}");
    let found: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            blocking_in(&name, &read_to_string(path).unwrap())
        })
        .collect();
    assert!(
        found.is_empty(),
        "a creating method or state() of a screen object blocks or reads a store; load it in a \
         task the object spawns and publish it through the stream: {found:?}"
    );
}

#[test]
fn the_probe_screen_is_scanned() {
    let source = "impl ProbeScreen {\n    pub fn state(&self) -> u8 {\n        self.store.read()\n    }\n}\n";
    assert_eq!(blocking_in("p.rs", source).len(), 1);
}

#[test]
fn a_creating_method_that_only_reads_memory_passes() {
    let source = "#[uniffi::export]\nimpl Core {\n    pub fn browse_screen(&self) -> Result<Arc<BrowseScreen>, ErrorCode> {\n        self.gate.enter()?;\n        Ok(BrowseScreen::open(self.gate.clone()))\n    }\n}\nimpl BrowseScreen {\n    pub(crate) fn open(gate: Gate) -> Arc<Self> {\n        let screen = Arc::new(Self::loading());\n        gate.runtime().spawn(async move { store.load().await });\n        screen\n    }\n    pub fn state(&self) -> State {\n        self.state.borrow().clone()\n    }\n}\n";
    assert!(blocking_in("browse.rs", source).is_empty());
}

/// The red fixture: the check must fail on a creating method and a `state()` that read a store.
#[test]
fn a_creating_method_and_a_state_that_read_the_store_fail() {
    let source = "#[uniffi::export]\nimpl Core {\n    pub fn browse_screen(&self) -> Result<Arc<BrowseScreen>, ErrorCode> {\n        let books = self.store.books()?;\n        Ok(BrowseScreen::open(books))\n    }\n}\n#[uniffi::export]\nimpl BrowseScreen {\n    pub fn state(&self) -> State {\n        self.runtime.block_on(self.load())\n    }\n}\n";
    assert_eq!(
        blocking_in("browse.rs", source),
        [
            "browse.rs: browse_screen calls [\"store\"]",
            "browse.rs: state calls [\".block_on(\"]"
        ]
    );
}

#[test]
fn a_command_may_read_the_store() {
    let source = "#[uniffi::export]\nimpl BrowseScreen {\n    pub fn refresh(&self) {\n        self.store.reload();\n    }\n}\n";
    assert!(blocking_in("browse.rs", source).is_empty());
}
