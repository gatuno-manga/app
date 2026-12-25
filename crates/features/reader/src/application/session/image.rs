//! The file of an image of a text chapter (#785), had the way an online page is.
//!
//! The reference the chapter wrote is resolved to a URL by the [`ImageAddresses`] port, and the
//! page cache fetches that URL with the one HTTP client: its size limit and its content-type
//! check apply. The request carries no credentials, also to the server, because the text of a
//! chapter is not the server's own. The images are not part of a download, so a
//! downloaded chapter asks for them the same way, and has none while the server does not answer.
//!
//! [`ImageAddresses`]: crate::domain::ImageAddresses

use std::collections::HashSet;
use std::path::PathBuf;

use super::{Served, Session, locked, undecodable};
use crate::domain::{Body, ImageSource, PageError, PageFiles, TextBody};

impl Session {
    /// The file of the image the text of the chapter shows from `source`.
    ///
    /// # Errors
    ///
    /// [`PageError`] says why there is none; [`PageError::OutOfRange`] when the chapter shows no
    /// such image, for which nothing is asked.
    pub async fn image(&self, source: &ImageSource) -> Result<PathBuf, PageError> {
        self.images.get(source).ok_or(PageError::OutOfRange)?;
        let request = self.ports.images.address(&self.chapter, source);
        let request = request.ok_or(PageError::Miss)?;
        let file = self.fetched(&request).await?;
        let served = Served {
            request,
            file: file.clone(),
        };
        locked(&self.shown).insert(source.clone(), served);
        Ok(file)
    }

    /// The caller found the file of the image gone when it opened it: the next request for the
    /// image fetches it again, once (decision 47).
    pub fn report_image_missing(&self, source: &ImageSource) {
        let served = locked(&self.shown).remove(source);
        missing(&*self.ports.pages, served);
    }

    /// The caller found the file of the image there but not decodable: the page cache drops it,
    /// once per file.
    pub fn report_image_undecodable(&self, source: &ImageSource) {
        let served = locked(&self.shown).remove(source);
        undecodable(&*self.ports.pages, served);
    }
}

fn missing(pages: &dyn PageFiles, served: Option<Served>) {
    if let Some(each) = served {
        pages.missing(&each.request);
    }
}

/// The references of the images of a text; none for another body or a text not parsed.
pub(super) fn shown_by(body: &Body) -> HashSet<ImageSource> {
    match body {
        Body::Text(TextBody {
            document: Ok(document),
            ..
        }) => document.images(),
        Body::Text(_) | Body::Pages | Body::Document { .. } => HashSet::new(),
    }
}
