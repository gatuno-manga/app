//! The plan of a chapter, from the manifest `content` fetches: the files it names.

use std::sync::Arc;
use std::time::Duration;

use gatuno_content::{ChapterContent, Content, DocumentFormat, Manifest, ManifestFailure};
use gatuno_core::{ChapterId, ErrorCode};

use crate::domain::{
    ByteCount, FileName, Manifests, PlanFailure, Planned, PortFuture, Snapshot, Source, Unplanned,
};

/// The manifests of `content`, fetched for a download.
#[derive(Debug, Clone)]
pub struct ContentManifests {
    content: Arc<Content>,
}

impl ContentManifests {
    /// The manifests over the content object.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }

    async fn fetch(&self, chapter: &ChapterId, receive: Duration) -> Result<Planned, Unplanned> {
        let manifest = self.content.fetch_chapter_manifest(chapter, receive).await;
        let manifest = manifest.map_err(refusal)?;
        Ok(Planned {
            sources: sources_of(&manifest)?,
            snapshot: Some(Snapshot::of(&manifest)),
        })
    }
}

const fn refusal(failure: ManifestFailure) -> Unplanned {
    let failed = match failure {
        ManifestFailure::TooMany(wait) => return Unplanned::TooMany(wait),
        ManifestFailure::Offline => PlanFailure::Offline,
        ManifestFailure::TimedOut => PlanFailure::TimedOut,
        ManifestFailure::Busy => PlanFailure::Busy,
        ManifestFailure::NotFound => PlanFailure::NotFound,
        ManifestFailure::SessionEnded => PlanFailure::SessionEnded,
        ManifestFailure::Failed(ErrorCode::NoAccess) => PlanFailure::NoAccess,
        ManifestFailure::Failed(_) => PlanFailure::Server,
    };
    Unplanned::Failed(failed)
}

impl Manifests for ContentManifests {
    fn plan<'port>(
        &'port self,
        chapter: &'port ChapterId,
        receive: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        Box::pin(self.fetch(chapter, receive))
    }
}

/// The files of a manifest (`DOWN-C8`).
///
/// Page images are `pages/0001.ext` in page order, the document file is `document.pdf` or
/// `document.epub`, and a text chapter has none: its content is in the manifest.
///
/// # Errors
/// [`PlanFailure::NotFound`] for a chapter with no content yet: the server is still working on
/// it, or it has no page or no file (`DOWN-C9`).
pub fn sources_of(manifest: &Manifest) -> Result<Vec<Source>, PlanFailure> {
    match &manifest.content {
        ChapterContent::Images { pages } if !pages.is_empty() => pages
            .iter()
            .enumerate()
            .map(|(position, page)| {
                let size = page.metadata.as_ref().and_then(|each| each.size_bytes);
                source(&page_name(position, &page.url), &page.url, size)
            })
            .collect(),
        ChapterContent::Document {
            format,
            url,
            size_bytes,
        } if !url.is_empty() => Ok(vec![source(&document_name(*format), url, *size_bytes)?]),
        ChapterContent::Text { .. } => Ok(Vec::new()),
        _ => Err(PlanFailure::NotFound),
    }
}

fn source(name: &str, url: &str, size: Option<u64>) -> Result<Source, PlanFailure> {
    Ok(Source {
        name: FileName::new(name).map_err(|_| PlanFailure::Unknown)?,
        url: url.to_owned(),
        size: size.map(ByteCount::new),
    })
}

fn page_name(position: usize, url: &str) -> String {
    format!(
        "pages/{:04}.{}",
        position.saturating_add(1),
        extension_of(url)
    )
}

fn document_name(format: DocumentFormat) -> String {
    format!("document.{}", format.name())
}

/// The extension of the path of `url`, or `img` when it has none usable: one to five lower case
/// letters or digits.
fn extension_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    let usable = |text: &&str| {
        (1..=5).contains(&text.len()) && text.chars().all(|each| each.is_ascii_alphanumeric())
    };
    last.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|text| usable(&text.as_str()))
        .unwrap_or_else(|| "img".to_owned())
}

#[cfg(test)]
mod tests {
    use super::extension_of;

    #[test]
    fn the_extension_is_the_last_one_of_the_path() {
        assert_eq!(
            extension_of("https://cdn.example/a/p1.WEBP?x=1.png"),
            "webp"
        );
        assert_eq!(extension_of("/s3/book/p1.jpg#top"), "jpg");
    }

    #[test]
    fn a_path_with_no_usable_extension_is_img() {
        assert_eq!(extension_of("https://cdn.example/a/page"), "img");
        assert_eq!(extension_of("https://cdn.example/a.b/page"), "img");
        assert_eq!(extension_of("https://cdn.example/page.toolong"), "img");
        assert_eq!(extension_of("https://cdn.example/page."), "img");
    }
}
