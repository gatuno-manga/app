//! Which file of a cover is stored: one rendition of at most [`COVER_WIDTH`] per book (#947).
//!
//! A list answer has `cover`, the 300 px rendition or the original when there is none, its
//! `coverMetadata`, and `coverVariants`, every rendition by width. Those are empty until the
//! server has processed the cover, and a width that is not below the original's is never made.
//! `GET /books/:id` answers the original and no rendition.

use serde::Deserialize;

use super::wire::CoverWire;
use crate::domain::{COVER_WIDTH, CoverMetadata};

/// One rendition of a cover.
#[derive(Deserialize)]
pub(super) struct Rendition {
    width: u32,
    url: String,
}

/// The cover fields of a book as an answer has them.
pub(super) struct Answered {
    pub(super) cover: Option<String>,
    pub(super) metadata: Option<CoverWire>,
    pub(super) renditions: Vec<Rendition>,
}

/// The address of the cover file to store, and what is known of that same file.
pub(super) fn chosen(answered: Answered) -> (Option<String>, Option<CoverMetadata>) {
    let metadata = answered.metadata.map(CoverMetadata::from);
    match widest(answered.renditions) {
        Some(found) => (Some(found.url), resized(metadata, found.width)),
        // The api writes a book with no cover as an empty address.
        None => (answered.cover.filter(|url| !url.is_empty()), metadata),
    }
}

fn widest(renditions: Vec<Rendition>) -> Option<Rendition> {
    renditions
        .into_iter()
        .filter(|each| each.width <= COVER_WIDTH && !each.url.is_empty())
        .max_by_key(|each| each.width)
}

/// The metadata of the rendition of `width`, from that of another file of the same picture. What
/// describes the picture stays; the size and the type of the other file do not.
fn resized(metadata: Option<CoverMetadata>, width: u32) -> Option<CoverMetadata> {
    let other = metadata?;
    if other.width == width {
        return Some(other);
    }
    Some(CoverMetadata {
        width,
        height: scaled(&other, width)?,
        size_bytes: None,
        mime_type: None,
        ..other
    })
}

/// The height at `width`, to the nearest pixel. `None` for a file said to have no width.
fn scaled(other: &CoverMetadata, width: u32) -> Option<u32> {
    let from = u64::from(other.width);
    let product = u64::from(other.height).checked_mul(u64::from(width))?;
    let rounded = product.checked_add(from / 2)?.checked_div(from)?;
    u32::try_from(rounded).ok()
}
