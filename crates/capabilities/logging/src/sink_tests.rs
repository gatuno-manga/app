//! The acceptance tests of the sinks: nothing secret reaches either, rotation, failed writes.

use std::fs::{metadata, read_to_string, remove_dir_all, write};

use crate::LineSink;
use crate::file_sink::FileSink;
use crate::test_support::capture;

/// Every secret the tests write; none may appear in a sink.
const SECRETS: [&str; 8] = [
    "tok-abc-123",
    "sid=cookie-value-77",
    "session=setcookie-88",
    "hunter2-password",
    "person@example.com",
    "X-Signature-9f8e",
    "refresh-secret-55",
    "eyJhbGciOi.eyJzdWIiOi.signature",
];

/// Logs a message.
fn event(message: &str) {
    tracing::info!("{message}");
}

/// Logs a message with an `authorization` field.
fn with_authorization(value: &str) {
    tracing::info!(authorization = value, "request");
}

/// Logs a message with a `cookie` field.
fn with_cookie(value: &str) {
    tracing::info!(cookie = value, "request");
}

/// Logs a message with a `password` field.
fn with_password(value: &str) {
    tracing::info!(password = value, "sign in");
}

/// Logs a message with the tokens as fields.
fn with_tokens(refresh: &str, jwt: &str) {
    tracing::info!(refreshToken = refresh, jwt = jwt, "refreshed");
}

/// Writes one event per way a secret can arrive.
fn log_secrets() {
    with_authorization("Bearer tok-abc-123");
    with_cookie("sid=cookie-value-77");
    event("Set-Cookie: session=setcookie-88; Path=/");
    with_password("hunter2-password");
    event(r#"body {"email":"person@example.com","password":"hunter2-password"}"#);
    event("user person@example.com signed in");
    event("GET https://cdn.example/a.png?X-Signature=X-Signature-9f8e&e=1");
    with_tokens("refresh-secret-55", "eyJhbGciOi.eyJzdWIiOi.signature");
}

#[test]
fn no_secret_reaches_the_memory_sink_or_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let ((), lines) = capture(dir.path(), 1 << 20, log_secrets);
    let on_disk: String = FileSink::files(dir.path())
        .iter()
        .map(|path| read_to_string(path).unwrap())
        .collect();
    assert_eq!(lines.len(), 8);
    for secret in SECRETS {
        assert!(
            !lines.join("\n").contains(secret),
            "{secret} reached a sink"
        );
        assert!(!on_disk.contains(secret), "{secret} reached the file");
    }
    assert!(on_disk.contains("https://cdn.example/a.png?[redacted]"));
}

#[test]
fn rotation_keeps_two_files_within_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let cap = 400_u64;
    let ((), lines) = capture(dir.path(), cap, || {
        (0..40).for_each(|index| event(&format!("line number {index} with some padding text")));
    });
    assert_eq!(lines.len(), 40);
    let files = FileSink::files(dir.path());
    assert_eq!(files.len(), 2);
    assert!(files[0].ends_with("gatuno.log.1"));
    assert!(files[1].ends_with("gatuno.log"));
    for file in files {
        let size = metadata(file).unwrap().len();
        assert!(size > 0 && size <= cap, "{size} bytes passes the cap");
    }
}

#[test]
fn a_failed_write_is_dropped_and_the_other_sink_keeps_the_line() {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    let ((), lines) = capture(&logs, 1 << 20, || {
        event("before");
        remove_dir_all(&logs).unwrap();
        // A file where the directory was: the sink cannot recreate it.
        write(&logs, b"in the way").unwrap();
        event("after");
    });
    assert_eq!(lines.len(), 2);
    assert!(lines.last().unwrap().ends_with("after"));
}

#[test]
fn the_file_sink_recreates_a_directory_removed_after_build() {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    let ((), _) = capture(&logs, 1 << 20, || {
        event("before");
        remove_dir_all(&logs).unwrap();
        event("after");
    });
    assert_eq!(FileSink::files(&logs).len(), 1);
}

#[test]
fn the_flushed_files_are_the_newest_first_and_never_an_empty_one() {
    let dir = tempfile::tempdir().unwrap();
    let sink = FileSink::new(dir.path(), 40);
    assert!(sink.flushed_files().is_empty());
    write(dir.path().join("gatuno.log"), b"").unwrap();
    assert!(sink.flushed_files().is_empty());
    sink.write(tracing::Level::INFO, "first");
    sink.write(tracing::Level::INFO, "second");
    let files = sink.flushed_files();
    assert_eq!(files.len(), 2);
    assert!(read_to_string(&files[0]).unwrap().ends_with("second\n"));
    assert!(read_to_string(&files[1]).unwrap().ends_with("first\n"));
}
