//! What a chapter holds as one text, for a caller that keeps its own copy of it: `downloads`
//! keeps the one a download was made with, which the cache replaces when the server changes the
//! chapter (#983).

use serde::{Deserialize, Serialize};

use super::scan_groups::{groups_of, groups_text};
use super::wire::{cover_of, cover_text};
use crate::domain::{ChapterContent, DocumentFormat, PageImage, ScanGroup, TextFormat};

#[derive(Serialize, Deserialize)]
struct Saved {
    content: Content,
    scan_groups: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Content {
    Images(Vec<Page>),
    Document {
        format: String,
        url: String,
        size_bytes: Option<u64>,
    },
    Text {
        format: String,
        content: String,
    },
}

#[derive(Serialize, Deserialize)]
struct Page {
    index: u32,
    url: String,
    metadata: Option<String>,
}

/// The text of `content` and `groups`; `None` for a chapter that is not ready, which holds
/// nothing to keep.
#[must_use]
pub fn saved_text(content: &ChapterContent, groups: &[ScanGroup]) -> Option<String> {
    let saved = Saved {
        content: wire_of(content)?,
        scan_groups: groups_text(groups),
    };
    serde_json::to_string(&saved).ok()
}

/// What [`saved_text`] wrote. `None` for any other text.
#[must_use]
pub fn saved_of(text: &str) -> Option<(ChapterContent, Vec<ScanGroup>)> {
    let saved: Saved = serde_json::from_str(text).ok()?;
    let groups = groups_of(saved.scan_groups.as_deref());
    Some((content_of(saved.content)?, groups))
}

fn wire_of(content: &ChapterContent) -> Option<Content> {
    match content {
        ChapterContent::Images { pages } => {
            Some(Content::Images(pages.iter().map(page_wire).collect()))
        }
        ChapterContent::Document {
            format,
            url,
            size_bytes,
        } => Some(Content::Document {
            format: format.name().to_owned(),
            url: url.clone(),
            size_bytes: *size_bytes,
        }),
        ChapterContent::Text { format, content } => Some(Content::Text {
            format: format.name().to_owned(),
            content: content.clone(),
        }),
        ChapterContent::NotReady(_) => None,
    }
}

fn page_wire(page: &PageImage) -> Page {
    Page {
        index: page.index,
        url: page.url.clone(),
        metadata: page.metadata.as_ref().and_then(cover_text),
    }
}

fn page_of(page: Page) -> PageImage {
    PageImage {
        index: page.index,
        url: page.url,
        metadata: page.metadata.as_deref().and_then(cover_of),
    }
}

fn content_of(content: Content) -> Option<ChapterContent> {
    match content {
        Content::Images(pages) => Some(ChapterContent::Images {
            pages: pages.into_iter().map(page_of).collect(),
        }),
        Content::Document {
            format,
            url,
            size_bytes,
        } => Some(ChapterContent::Document {
            format: DocumentFormat::from_name(&format)?,
            url,
            size_bytes,
        }),
        Content::Text { format, content } => Some(ChapterContent::Text {
            format: TextFormat::from_name(&format)?,
            content,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{saved_of, saved_text};
    use crate::domain::{
        ChapterContent, DocumentFormat, ImageMetadata, PageImage, ScanGroup, TextFormat, Unfinished,
    };

    fn round_trip(content: ChapterContent) {
        let groups = vec![ScanGroup::new("Group", Some("https://g.example")).expect("group")];
        let text = saved_text(&content, &groups).expect("saved");
        assert_eq!(saved_of(&text), Some((content, groups)));
    }

    #[test]
    fn pages_read_back_as_they_were_written() {
        round_trip(ChapterContent::Images {
            pages: vec![PageImage {
                index: 7,
                url: "/s3/p.webp".to_owned(),
                metadata: Some(ImageMetadata {
                    width: 800,
                    height: 1200,
                    size_bytes: Some(5),
                    mime_type: Some("image/webp".to_owned()),
                    blur_hash: Some("LEHV6n".to_owned()),
                    dominant_color: Some("#fff".to_owned()),
                    p_hash: Some("ab".to_owned()),
                    entropy: Some(1.5),
                    format_origin: Some("png".to_owned()),
                }),
            }],
        });
    }

    #[test]
    fn a_document_and_a_text_read_back_as_they_were_written() {
        round_trip(ChapterContent::Document {
            format: DocumentFormat::Epub,
            url: "/s3/b.epub".to_owned(),
            size_bytes: None,
        });
        round_trip(ChapterContent::Text {
            format: TextFormat::Html,
            content: "<p>a</p>".to_owned(),
        });
    }

    #[test]
    fn a_chapter_that_is_not_ready_is_not_saved_and_other_text_is_not_read() {
        let waiting = ChapterContent::NotReady(Unfinished::Processing);
        assert_eq!(saved_text(&waiting, &[]), None);
        assert_eq!(saved_of("{}"), None);
    }
}
