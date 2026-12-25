//! Reads the log calls of every crate and fails on one that names an account, before the
//! redaction has to catch it: a topic, a user id, a name, an email, a token or a device id.

#![cfg(test)]

use std::fs::{read_dir, read_to_string};
use std::path::{Path, PathBuf};

use gatuno_logging::redact::is_secret_field;

const MACROS: [&str; 5] = [
    "tracing::error!(",
    "tracing::warn!(",
    "tracing::info!(",
    "tracing::debug!(",
    "tracing::trace!(",
];

/// The Rust files under the `src` directories of `dir`; tests and benches log what they like.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let entries = read_dir(dir).unwrap().map(|entry| entry.unwrap().path());
    let skipped = ["target", "tests", "benches", "examples"];
    entries
        .filter(|path| !skipped.iter().any(|name| path.ends_with(name)))
        .flat_map(|path| sources_at(&path))
        .collect()
}

fn sources_at(path: &Path) -> Vec<PathBuf> {
    let name = path.file_stem().unwrap().to_str().unwrap();
    if path.is_dir() {
        return sources(path);
    }
    let is_source = path.extension().is_some_and(|end| end == "rs") && !name.ends_with("tests");
    is_source.then(|| path.to_path_buf()).into_iter().collect()
}

/// The arguments of every log call in a source text.
fn calls(source: &str) -> Vec<&str> {
    let after = MACROS.iter().flat_map(|name| source.split(name).skip(1));
    after.map(arguments).collect()
}

/// The text up to the parenthesis that closes the one open before `rest`. Parentheses in the
/// text of a message come in pairs.
fn arguments(rest: &str) -> &str {
    let mut open = 1_u32;
    let closing = rest.find(|character| {
        open = match character {
            '(' => open.saturating_add(1),
            ')' => open.saturating_sub(1),
            _ => open,
        };
        open == 0
    });
    rest.get(..closing.expect("a closed call")).unwrap()
}

/// The identifiers of a call: outside its string literals, and in the `{...}` of its message.
fn identifiers(call: &str) -> Vec<&str> {
    let code = call.split('"').step_by(2);
    let texts = call.split('"').skip(1).step_by(2);
    let held = texts.flat_map(|text| text.split('{').skip(1));
    code.chain(held.filter_map(|part| part.split(['}', ':']).next()))
        .flat_map(|part| part.split(|letter: char| !letter.is_alphanumeric() && letter != '_'))
        .filter(|word| !word.is_empty())
        .collect()
}

fn raw_accounts(source: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for call in calls(source) {
        found.extend(
            identifiers(call)
                .into_iter()
                .filter(|word| is_secret_field(word)),
        );
    }
    found
}

#[test]
fn no_log_call_names_an_account() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = sources(&crates);
    let mut seen = 0_usize;
    for file in files {
        let source = read_to_string(&file).unwrap();
        seen = seen.saturating_add(calls(&source).len());
        let found = raw_accounts(&source);
        assert!(found.is_empty(), "{} logs {found:?}", file.display());
    }
    // The calls are found by their text, so a change of style must not empty the check.
    assert!(seen > 30, "only {seen} log calls were read");
}

#[test]
fn a_call_that_logs_an_account_is_found() {
    for (call, word) in [
        (r#"tracing::warn!(topic, "refused");"#, "topic"),
        (r#"tracing::warn!(who = %scope.user_id(), "x");"#, "user_id"),
        (r#"tracing::info!("signed in as {username}");"#, "username"),
    ] {
        assert_eq!(raw_accounts(call), [word]);
    }
    let kept = r#"tracing::warn!(%cause, chapter = id.as_str(), "the token of a name");"#;
    assert!(raw_accounts(kept).is_empty());
}
