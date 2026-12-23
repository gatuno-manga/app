//! What the tests of the cover store and of the page cache share: a stored file that lost
//! its bytes, and what a store holds once the image was asked again.

use std::path::Path;

/// Bytes that start as a PNG: the image every test server answers.
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";

/// What a store holds after an image was asked again: the bytes of the file answered, the
/// other files, the rows, and the requests the server saw.
pub type Recovered = (Vec<u8>, usize, i64, usize);

/// A whole file that is the only one, with one row, after a second download.
#[must_use]
pub fn downloaded_again() -> Recovered {
    (PNG.to_vec(), 0, 1, 2)
}

/// Leaves `bytes` in the file, as a power loss does to a file that was never synced.
///
/// # Panics
/// When the file cannot be written, which fails the test.
pub fn leave(file: &Path, bytes: &[u8]) {
    std::fs::write(file, bytes).expect("rewritten");
}
