//! Adapters layer of the reader feature: implementations of the ports.
//!
//! One module per format. Each turns its input into [`Event`](crate::domain::Event)s for the
//! one builder, so the three formats give the same model.

mod addresses;
mod documents;
mod html;
mod markdown;
mod plain;

use crate::application::DocumentParser;
use crate::domain::{Document, TextFormat};

/// Parses HTML with `html5ever`, Markdown with `pulldown-cmark` and plain text by hand.
#[derive(Debug, Clone, Copy, Default)]
pub struct FormatParser;

impl DocumentParser for FormatParser {
    fn parse(&self, format: TextFormat, text: &str) -> Document {
        match format {
            TextFormat::Html => html::parse(text),
            TextFormat::Markdown => markdown::parse(text),
            TextFormat::Plain => plain::parse(text),
        }
    }
}

mod progress;
mod sources;
mod texts;

pub use crate::adapters::addresses::{MAX_IMAGE_URL_BYTES, ServerAddresses, image_url};
pub use crate::adapters::documents::{DOWNLOAD_DEADLINE, DiskDocuments, KEPT_FILES};
pub use crate::adapters::progress::StoredReports;
pub use crate::adapters::sources::{ContentManifests, DiskPages, HttpReach, ReadingDownloads};
pub use crate::adapters::texts::ParsedText;
