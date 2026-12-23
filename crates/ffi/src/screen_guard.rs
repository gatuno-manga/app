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
//!
//! Known limits: raw strings (`r"..."`) are not skipped when looking for the end of a `spawn(`
//! call, a handle is recognised by the name of the field or variable (`store`, `http`, `client`),
//! and a call that reaches a store through a helper function is not seen.

#![cfg(test)]

use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

use crate::constructor_guard::impl_type;
use crate::gate_guard::block;

/// What blocks or reaches a file, the network or a store, as text of the body. A screen object
/// that needs one loads it in a spawned task.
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
    "Store::open(",
    "Store::new(",
    "Client::new(",
    "Client::builder(",
];

/// The words of a name that mark a handle to a store, the network or a file: calling a method on
/// it (other than `clone`) reads or writes it. Handing the handle on with `clone()` is allowed.
const HANDLES: &[&str] = &["store", "http", "client"];

/// The members allowed to call something of [`FORBIDDEN`], by file (relative to `src`) and
/// member, each with why.
const REVIEWED: &[(&str, &str, &str)] = &[];

/// The depth after `letter`, which counts the parentheses.
fn depth_after(depth: usize, letter: char) -> usize {
    match letter {
        '(' => depth.saturating_add(1),
        ')' => depth.saturating_sub(1),
        _ => depth,
    }
}

/// How many characters the string or character literal at the start of `rest` takes, or 0.
fn literal_len(rest: &[char]) -> usize {
    let escaped_char = rest.get(1) == Some(&'\\') || rest.get(2) == Some(&'\'');
    match rest.first() {
        Some('"') => quoted(rest, '"'),
        Some('\'') if escaped_char => quoted(rest, '\''),
        _ => 0,
    }
}

/// The length of the literal that `rest` opens with the quote `quote`.
fn quoted(rest: &[char], quote: char) -> usize {
    let mut escaped = false;
    let closes = rest.iter().enumerate().skip(1).find(|(_, letter)| {
        let closing = !escaped && **letter == quote;
        escaped = !escaped && **letter == '\\';
        closing
    });
    closes.map_or(rest.len(), |(position, _)| position.saturating_add(1))
}

/// Spaces of the same byte length as `letters`.
fn blank(letters: &[char]) -> String {
    letters
        .iter()
        .map(|letter| " ".repeat(letter.len_utf8()))
        .collect()
}

/// `text` with the inside of its string and character literals blanked, byte for byte.
fn mask(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let mut masked = String::new();
    let mut index = 0_usize;
    while index < letters.len() {
        let rest = letters.get(index..).unwrap_or(&[]);
        let skip = literal_len(rest);
        masked.push_str(&blank(rest.get(..skip).unwrap_or(&[])));
        masked.extend(rest.first().filter(|_| skip == 0));
        index = index.saturating_add(skip.max(1));
    }
    masked
}

/// Where the parenthesis `tail` is inside of closes, not counting those in literals.
fn closing(tail: &str) -> &str {
    let mut depth = 1_usize;
    let end = mask(tail).char_indices().find(|(_, letter)| {
        depth = depth_after(depth, *letter);
        depth == 0
    });
    end.map_or("", |(position, _)| tail.get(position..).unwrap_or(""))
}

/// Whether the `spawn(` at `start` of `source` is a call of `spawn`, not of `respawn` or alike.
fn is_spawn_call(source: &str, start: usize) -> bool {
    let before = source
        .get(..start)
        .and_then(|text| text.chars().next_back());
    !before.is_some_and(|letter| letter.is_alphanumeric() || letter == '_')
}

/// Where the next call of `spawn` starts in `text`.
fn next_spawn(text: &str) -> Option<usize> {
    let mut calls = text.match_indices("spawn(");
    calls
        .find(|(start, _)| is_spawn_call(text, *start))
        .map(|(start, _)| start)
}

/// `source` without the arguments of its `spawn(` calls.
fn without_spawned(source: &str) -> String {
    let mut kept = String::new();
    let mut rest = source;
    while let Some(start) = next_spawn(rest) {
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

/// Whether `name` is a handle to a store, the network or a file.
fn is_handle(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.split('_').any(|word| HANDLES.contains(&word))
}

/// The call on a handle that a pair of names of a path (`handle.method`) makes, other than `clone`.
fn handle_call(pair: &[&str]) -> Option<String> {
    let (handle, method) = (pair.first()?, pair.get(1)?);
    let reads = is_handle(handle) && !method.is_empty() && *method != "clone";
    reads.then(|| format!("{handle}.{method}"))
}

/// The calls on a handle in one run of a path, as `self.store.books`.
fn calls_in(chunk: &str) -> Vec<String> {
    let parts: Vec<&str> = chunk.split('.').collect();
    parts.windows(2).filter_map(handle_call).collect()
}

/// Whether `letter` cannot be part of a path of names.
fn ends_path(letter: char) -> bool {
    !(letter.is_alphanumeric() || letter == '_' || letter == '.')
}

/// The calls on a handle to a store, the network or a file in `body`, other than `clone`.
fn handle_calls(body: &str) -> Vec<String> {
    body.split(ends_path).flat_map(calls_in).collect()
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

/// What the body that starts at `start` calls outside a spawned task that blocks or reads a store.
fn forbidden_in(source: &str, start: usize) -> Vec<String> {
    let body = without_spawned(&code(block(source.get(start..).unwrap_or(""))));
    let tokens = FORBIDDEN.iter().filter(|token| body.contains(*token));
    tokens
        .map(|token| (*token).to_owned())
        .chain(handle_calls(&body))
        .collect()
}

/// Whether the function `name` with this `signature` runs on the main thread: it is `state` of a
/// screen object or creates one, and is not async.
fn on_main_thread(signature: &str, name: &str, owner: Option<&str>) -> bool {
    let state = name == "state" && owner.is_some_and(|owner| owner.ends_with("Screen"));
    !signature.contains("async fn") && (state || creates_a_screen(signature, owner))
}

/// The name of the function a line declares, with any qualifiers: `pub`, `pub(crate)`,
/// `async`, `const`, `unsafe`, `extern "C"`. (`gate_guard::declared` takes only the first three
/// and no restriction, so it never sees `pub(crate) fn open`.)
fn declared_fn(line: &str) -> Option<&str> {
    let (before, after) = line.trim_start().split_once("fn ")?;
    let mut unrestricted = before.to_owned();
    while let Some(open) = unrestricted.find("pub(") {
        let close = unrestricted.get(open..)?.find(')')?;
        unrestricted.replace_range(open..=open.saturating_add(close), "pub");
    }
    let qualifiers = ["pub", "async", "const", "unsafe", "extern", "\"C\""];
    let only_qualifiers = unrestricted
        .split_whitespace()
        .all(|word| qualifiers.contains(&word));
    only_qualifiers.then(|| after.split(['(', '<']).next().unwrap_or(after))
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

/// The members of `source` that run on the main thread, with where each starts.
fn main_thread_members(source: &str) -> Vec<(&str, usize)> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let starts = line_starts(&lines);
    lines
        .iter()
        .enumerate()
        .filter_map(|(number, line)| Some((number, declared_fn(line)?, *starts.get(number)?)))
        .filter(|(number, name, start)| {
            on_main_thread(signature(source, *start), name, owner_of(&lines, *number))
        })
        .map(|(_, name, start)| (name, start))
        .collect()
}

/// Whether the member `name` of `file` is named in [`REVIEWED`].
fn is_reviewed(file: &str, name: &str) -> bool {
    REVIEWED
        .iter()
        .any(|(path, member, _)| *path == file && *member == name)
}

/// The members of `source` that run on the main thread and call something forbidden.
fn blocking_in(file: &str, source: &str) -> Vec<String> {
    main_thread_members(source)
        .into_iter()
        .filter(|(name, _)| !is_reviewed(file, name))
        .filter_map(|(name, start)| {
            let used = forbidden_in(source, start);
            (!used.is_empty()).then(|| format!("{file}: {name} calls {used:?}"))
        })
        .collect()
}

/// Whether `source` has the main-thread member `member`.
fn has_member(source: &str, member: &str) -> bool {
    let members = main_thread_members(source);
    members.iter().any(|(found, _)| *found == member)
}

/// What is wrong with one entry of the reviewed members, if anything.
fn problem(entry: &(&str, &str, &str), sources: &[(String, String)]) -> Option<String> {
    let (file, member, reason) = entry;
    let scanned = sources.iter().find(|(name, _)| name == file);
    if reason.trim().is_empty() {
        return Some(format!("{file}: {member} has no reason"));
    }
    let real = scanned.is_some_and(|(_, source)| has_member(source, member));
    (!real).then(|| format!("{file}: {member} is not a main-thread member"))
}

/// What is wrong with `reviewed`: an entry with no reason, or naming a member that is not a
/// main-thread member of a scanned file (so it would silently exempt nothing).
fn reviewed_problems(reviewed: &[(&str, &str, &str)], sources: &[(String, String)]) -> Vec<String> {
    reviewed
        .iter()
        .filter_map(|entry| problem(entry, sources))
        .collect()
}

fn expand(path: PathBuf) -> Vec<PathBuf> {
    if path.is_dir() {
        rust_files(&path)
    } else {
        vec![path]
    }
}

fn rust_files(directory: &Path) -> Vec<PathBuf> {
    read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .flat_map(expand)
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .filter(|path| !path.ends_with("screen_guard.rs"))
        .collect()
}

/// A source under `src` read as its path relative to it and its text.
fn read_source(root: &Path, path: &Path) -> Option<(String, String)> {
    let relative = path.strip_prefix(root).ok()?;
    let name = relative.to_string_lossy().replace('\\', "/");
    Some((name, read_to_string(path).ok()?))
}

/// Every source under `src`, named by its path relative to it.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let paths = rust_files(&root);
    paths
        .iter()
        .filter_map(|path| read_source(&root, path))
        .collect()
}

#[test]
fn a_screen_member_on_the_main_thread_reads_only_memory() {
    let sources = sources();
    assert!(sources.len() > 1, "the scan found no sources");
    let found: Vec<String> = sources
        .iter()
        .flat_map(|(name, source)| blocking_in(name, source))
        .collect();
    assert!(
        found.is_empty(),
        "a creating method or state() of a screen object blocks or reads a store; load it in a \
         task the object spawns and publish it through the stream: {found:?}"
    );
}

#[test]
fn the_real_sources_have_screen_members_to_scan() {
    let scanned: usize = sources()
        .iter()
        .map(|(_, source)| main_thread_members(source).len())
        .sum();
    assert!(scanned > 0, "no creating method or state() was found");
}

#[test]
fn every_reviewed_member_has_a_reason_and_exists() {
    assert_eq!(
        reviewed_problems(REVIEWED, &sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_reviewed_entry_without_a_reason_or_member_is_a_problem() {
    let sources = [(
        "b.rs".to_owned(),
        "impl BrowseScreen {\n    pub fn state(&self) -> u8 {\n        1\n    }\n}\n".to_owned(),
    )];
    let reviewed = [
        ("b.rs", "state", " "),
        ("b.rs", "gone", "why"),
        ("b.rs", "state", "why"),
    ];
    assert_eq!(
        reviewed_problems(&reviewed, &sources),
        [
            "b.rs: state has no reason",
            "b.rs: gone is not a main-thread member"
        ]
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
            "browse.rs: browse_screen calls [\"store.books\"]",
            "browse.rs: state calls [\".block_on(\"]"
        ]
    );
}

#[test]
fn a_command_may_read_the_store() {
    let source = "#[uniffi::export]\nimpl BrowseScreen {\n    pub fn refresh(&self) {\n        self.store.reload();\n    }\n}\n";
    assert!(blocking_in("browse.rs", source).is_empty());
}

#[test]
fn a_pub_crate_creating_method_that_blocks_fails() {
    let source = "impl BrowseScreen {\n    pub(crate) fn open(gate: Gate) -> Arc<Self> {\n        gate.runtime().block_on(load());\n        Arc::new(Self::loading())\n    }\n}\n";
    assert_eq!(
        blocking_in("browse.rs", source),
        ["browse.rs: open calls [\".block_on(\"]"]
    );
    let file = "impl BrowseScreen {\n    pub(in crate::x) unsafe fn open() -> Arc<Self> {\n        let _ = fs::read(\"a\");\n        Arc::new(Self::loading())\n    }\n}\n";
    assert_eq!(
        blocking_in("browse.rs", file),
        ["browse.rs: open calls [\"fs::\"]"]
    );
}

#[test]
fn a_pub_crate_creating_method_that_spawns_the_load_passes() {
    let source = "impl BrowseScreen {\n    pub(crate) fn open(gate: Gate, store: Store) -> Arc<Self> {\n        let screen = Arc::new(Self::loading());\n        gate.runtime().spawn(async move { let _ = fs::read(\"a\"); store.load().await; });\n        screen\n    }\n}\n";
    assert_eq!(main_thread_members(source).len(), 1);
    assert!(blocking_in("browse.rs", source).is_empty());
}

#[test]
fn handing_a_cloned_store_handle_to_open_passes() {
    let source = "#[uniffi::export]\nimpl Core {\n    pub fn browse_screen(&self) -> Result<Arc<BrowseScreen>, ErrorCode> {\n        let restore = Stored::default();\n        Ok(BrowseScreen::open(self.gate.clone(), self.store.clone(), HttpClient::default(), restore))\n    }\n}\n";
    assert_eq!(main_thread_members(source).len(), 1);
    assert!(blocking_in("core.rs", source).is_empty());
}

#[test]
fn respawn_does_not_exempt_and_literals_do_not_end_a_spawn() {
    let respawn = "impl BrowseScreen {\n    pub(crate) fn open(gate: Gate) -> Arc<Self> {\n        gate.respawn(async { fs::read(\"a\") });\n        Arc::new(Self::loading())\n    }\n}\n";
    assert_eq!(blocking_in("b.rs", respawn).len(), 1);
    let literal = "impl BrowseScreen {\n    pub(crate) fn open(gate: Gate) -> Arc<Self> {\n        gate.spawn(async { log(\")\", ')'); });\n        gate.runtime().block_on(load());\n        Arc::new(Self::loading())\n    }\n}\n";
    assert_eq!(blocking_in("b.rs", literal).len(), 1);
}
