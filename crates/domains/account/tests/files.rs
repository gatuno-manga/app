//! What an upload opens: only a regular file, and nothing it would wait for (#813).

#![cfg(test)]

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gatuno_account::adapters::DiskImages;
use gatuno_account::domain::{FileRead, FileUnreadable, ImageFiles};
use gatuno_testkit::block_on;
use rustix::fs::{CWD, FileType, Mode, mknodat};
use tempfile::TempDir;

/// Only reached when the read waits for something, which is the failure.
const LIMIT: Duration = Duration::from_secs(5);
const IMAGE: &[u8] = b"\x89PNG\r\n\x1a\npixels";

type Answer = Result<FileRead, FileUnreadable>;

/// What a read of `path` answers; `None` when it does not end.
async fn read(path: &Path) -> Option<Answer> {
    let read = tokio::time::timeout(LIMIT, DiskImages.read(path, 1024)).await;
    if read.is_err() {
        // Lets a reader that waits for a writer go, so the test fails and does not hang.
        drop(OpenOptions::new().read(true).write(true).open(path));
    }
    read.ok()
}

fn answer(path: &Path) -> Option<Answer> {
    block_on(read(path)).expect("runtime")
}

/// Whether a read of `path` ends, and in refusal.
fn is_refused(path: &Path) -> bool {
    answer(path) == Some(Err(FileUnreadable))
}

/// A directory of the test, and a path in it.
fn place(name: &str) -> (TempDir, PathBuf) {
    let directory = TempDir::new().expect("directory");
    let path = directory.path().join(name);
    (directory, path)
}

fn fifo(path: &Path) {
    let mode = Mode::RUSR | Mode::WUSR;
    mknodat(CWD, path, FileType::Fifo, mode, 0).expect("fifo");
}

#[test]
fn a_fifo_nobody_writes_to_is_unreadable_and_does_not_block() {
    let (_directory, path) = place("fifo.png");
    fifo(&path);
    assert_eq!(answer(&path), Some(Err(FileUnreadable)));
}

#[test]
fn a_fifo_that_holds_an_image_is_unreadable() {
    let (_directory, path) = place("fifo.png");
    fifo(&path);
    let both_ends = OpenOptions::new().read(true).write(true).open(&path);
    let mut both_ends = both_ends.expect("open");
    both_ends.write_all(IMAGE).expect("written");
    let answer = block_on(async {
        let answer = read(&path).await;
        // The end of the pipe, for a reader that waits for more of it.
        drop(both_ends);
        answer
    });
    assert_eq!(answer.expect("runtime"), Some(Err(FileUnreadable)));
}

#[test]
fn a_directory_a_socket_and_a_device_are_unreadable() {
    let (directory, path) = place("socket.png");
    let _listener = UnixListener::bind(&path).expect("socket");
    let paths = [directory.path(), &path, Path::new("/dev/zero")];
    assert_eq!(paths.map(is_refused), [true; 3]);
}

#[test]
fn a_link_is_what_it_points_to() {
    let (directory, link) = place("link.png");
    let (image, pipe) = (
        directory.path().join("a.png"),
        directory.path().join("pipe"),
    );
    std::fs::write(&image, IMAGE).expect("written");
    fifo(&pipe);
    symlink(&image, &link).expect("link");
    assert_eq!(answer(&link), Some(Ok(FileRead::Whole(IMAGE.to_vec()))));
    for target in [&pipe, directory.path(), Path::new("gone")] {
        std::fs::remove_file(&link).expect("removed");
        symlink(target, &link).expect("link");
        assert!(is_refused(&link), "{}", target.display());
    }
}

/// It is read, and refused later for its type.
#[test]
fn an_empty_file_is_read_as_no_bytes() {
    let (_directory, path) = place("empty.png");
    std::fs::write(&path, b"").expect("written");
    assert_eq!(answer(&path), Some(Ok(FileRead::Whole(Vec::new()))));
}
