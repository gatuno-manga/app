//! `Core` is the only object with a `UniFFI` constructor (#586). Kotlin gets every other object
//! from a `Core` accessor or from a method of another object, so a screen test replaces them with
//! fakes of the generated classes. A second constructor would let feature code build one.

#![cfg(test)]

use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

const CONSTRUCTOR: &str = "#[uniffi::constructor";
const ALLOWED_TYPE: &str = "Core";

/// `<T> Store<T>` without the generic parameter list the header opens with.
fn without_generics(target: &str) -> &str {
    target
        .trim_start()
        .strip_prefix('<')
        .and_then(|rest| rest.split_once("> "))
        .map_or(target, |(_, tail)| tail)
}

/// The type an `impl` header is for: `impl Core {` and `impl<T> Trait for Core {` give `Core`.
#[expect(
    clippy::redundant_pub_crate,
    reason = "shared by the other guards; the module is private"
)]
pub(crate) fn impl_type(line: &str) -> Option<&str> {
    let header = line.trim().strip_prefix("impl")?;
    let header = header.split('{').next().unwrap_or(header);
    let target = header.rsplit(" for ").next().unwrap_or(header);
    let target = without_generics(target);
    target
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .find(|word| !word.is_empty())
}

fn place(number: usize, owner: Option<&str>) -> String {
    format!(
        "line {} (impl {})",
        number.saturating_add(1),
        owner.unwrap_or("?")
    )
}

/// One entry per `#[uniffi::constructor]` in `source` that sits outside `impl Core`.
fn offending_constructors(source: &str) -> Vec<String> {
    let lines: Vec<(usize, &str)> = source.lines().enumerate().collect();
    lines
        .iter()
        .filter(|(_, line)| line.trim_start().starts_with(CONSTRUCTOR))
        .filter_map(|(number, _)| {
            let before = lines.iter().take(*number).rev();
            let owner = before.into_iter().find_map(|(_, line)| impl_type(line));
            (owner != Some(ALLOWED_TYPE)).then(|| place(*number, owner))
        })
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
        .collect()
}

#[test]
fn only_core_has_a_uniffi_constructor() {
    let files = rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(files.len() > 1, "the scan found no sources: {files:?}");
    let found: Vec<String> = files
        .iter()
        .flat_map(|path| {
            offending_constructors(&read_to_string(path).unwrap())
                .into_iter()
                .map(|place| format!("{}: {place}", path.display()))
        })
        .collect();
    assert!(
        found.is_empty(),
        "an object other than Core has a #[uniffi::constructor]: {found:?}"
    );
}

#[test]
fn a_constructor_on_core_passes() {
    let source = "#[uniffi::export]\nimpl Core {\n    #[uniffi::constructor]\n    pub fn new() -> Self {}\n}\n";
    assert!(offending_constructors(source).is_empty());
}

/// The red fixture: the check must fail on an object that gives itself a constructor.
#[test]
fn a_constructor_on_another_object_fails() {
    let source = "#[derive(uniffi::Object)]\npub struct Session;\n\n#[uniffi::export]\nimpl Session {\n    #[uniffi::constructor]\n    pub fn new() -> Self { Self }\n}\n";
    assert_eq!(offending_constructors(source).len(), 1);
}

#[test]
fn a_named_constructor_on_a_generic_impl_fails() {
    let source = "#[uniffi::export]\nimpl<T> Store<T> {\n    #[uniffi::constructor(name = \"open\")]\n    pub fn open() -> Self {}\n}\n";
    assert_eq!(offending_constructors(source).len(), 1);
}
