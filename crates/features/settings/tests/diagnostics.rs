//! The diagnostics over the real logger, which a process installs once: one test in this binary.

use std::fs::{File, read_to_string};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use gatuno_logging::{LogLevel, Logging, MAX_FILE_BYTES};
use gatuno_settings::adapters::LoggerFiles;
use gatuno_settings::application::Diagnostics;

static LOGGING: OnceLock<Logging> = OnceLock::new();

const EMAIL: &str = "reader@example.com";
const TOKEN: &str = "tok-abc-123";
const PASSWORD: &str = "hunter2-password";
const COOKIE: &str = "sid=cookie-value-77";
const ADDRESS: &str = "https://ana:address-secret@books.example/api";

/// The diagnostics over the one logger of this process, or `None` when it is already there.
fn diagnostics(directory: &Path) -> Option<Diagnostics> {
    let logging = Logging::build(directory, LogLevel::Info).ok()?;
    LOGGING.set(logging).ok()?;
    Some(Diagnostics::new(Arc::new(LoggerFiles::new(LOGGING.get()))))
}

fn say(message: &str) {
    tracing::info!("{message}");
}

fn say_with_fields() {
    tracing::info!(accessToken = TOKEN, password = PASSWORD, "sign in");
}

fn log_secrets() {
    say_with_fields();
    say(&format!("{EMAIL} signed in"));
    say(&format!("sent Authorization: Bearer {TOKEN}"));
    say(&format!("Cookie: {COOKIE}"));
    say(&format!("connecting to {ADDRESS}"));
}

/// Writes more than one file holds, without passing what two hold.
fn fill_a_file() {
    let line = "x".repeat(100_000);
    (0..MAX_FILE_BYTES.div_ceil(100_000)).for_each(|_| say(&line));
}

fn names(files: &[PathBuf]) -> Vec<&str> {
    files
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .collect()
}

fn text_of(files: &[PathBuf]) -> Result<String> {
    files.iter().map(read_to_string).collect()
}

fn check_listing(diagnostics: &Diagnostics, expected: &[&str]) {
    assert_eq!(names(&diagnostics.log_files()), expected);
}

#[test]
fn the_files_are_listed_newest_first_after_a_rotation_and_hold_no_secret() {
    let directory = tempfile::tempdir().unwrap();
    let diagnostics = diagnostics(directory.path()).unwrap();
    check_listing(&diagnostics, &[]);
    File::create(directory.path().join("gatuno.log")).unwrap();
    check_listing(&diagnostics, &[]);

    log_secrets();
    check_listing(&diagnostics, &["gatuno.log"]);
    fill_a_file();
    say("the last line");
    check_listing(&diagnostics, &["gatuno.log", "gatuno.log.1"]);

    let files = diagnostics.log_files();
    let text = text_of(&files).unwrap();
    assert!(text_of(&files[..1]).unwrap().ends_with("the last line\n"));
    assert!(text.contains("signed in") && text.contains("[redacted]"));
    let secrets = [EMAIL, TOKEN, PASSWORD, "cookie-value-77", "address-secret"];
    let leaked: Vec<_> = secrets.iter().filter(|one| text.contains(**one)).collect();
    assert!(leaked.is_empty(), "in the export: {leaked:?}");
}

#[test]
fn without_a_logger_there_is_no_file() {
    check_listing(&Diagnostics::new(Arc::new(LoggerFiles::new(None))), &[]);
}
