//! Where an image of a text chapter is (#785): the reference the chapter wrote, as a URL.
//!
//! # The chapter base
//!
//! The base is `<server address>/chapters/<chapter id>/`. The api sends the text of a chapter as
//! it was uploaded, with no base of its own, in the answer of `GET /chapters/<chapter id>`; the
//! images it mirrors are rewritten to full URLs, and it serves nothing for a relative one. So the
//! base is the address the text came from, taken as a directory: a relative reference reaches
//! what is under its own chapter and no other path of the server.
//!
//! # No credentials
//!
//! Every request is [`Access::Anonymous`], on the server too. The text of a chapter is written by
//! whoever uploaded it or by the site it was scraped from, and the api has `GET` routes that act
//! for the user, such as its sign-out of every device. The images the api mirrors are in public
//! storage, so none needs a token.
//!
//! # Never a path
//!
//! The reference is joined by the URL parser the client sends with, so what is checked here is
//! what is requested. It is never percent-decoded. A relative one must land under the base, also
//! though [`ImageSource`] already refuses every reference that could leave it.

use std::sync::Arc;

use gatuno_core::{ChapterId, ServerAddress};
use gatuno_http::{Http, endpoint};
use url::Url;

use crate::domain::{Access, ImageAddresses, ImageSource, PageRequest};

/// The longest URL of an image that is asked for, in bytes. A text holds up to 2 MiB in one
/// reference; servers refuse a request line longer than about this.
pub const MAX_IMAGE_URL_BYTES: usize = 8_192;

/// The addresses under the server of the client.
#[derive(Debug, Clone)]
pub struct ServerAddresses {
    http: Arc<Http>,
}

impl ServerAddresses {
    /// The port over the client, which knows the server.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl ImageAddresses for ServerAddresses {
    fn address(&self, chapter: &ChapterId, source: &ImageSource) -> Option<PageRequest> {
        let url = image_url(self.http.base_url()?, chapter, source)?;
        Some(PageRequest {
            resource_id: url.clone(),
            source: url,
            access: Access::Anonymous,
        })
    }
}

/// The URL of `source`, written in the text of `chapter` on `server`, without its fragment.
///
/// `None` for one longer than [`MAX_IMAGE_URL_BYTES`], one with a user name or password, one that
/// is not a URL, and a relative one that is not something under the chapter base.
#[must_use]
pub fn image_url(
    server: &ServerAddress,
    chapter: &ChapterId,
    source: &ImageSource,
) -> Option<String> {
    let text = Some(source.as_str()).filter(|text| text.len() <= MAX_IMAGE_URL_BYTES)?;
    let mut url = if is_absolute(text) {
        Url::parse(text).ok()?
    } else {
        under(&chapter_base(server, chapter)?, text)?
    };
    url.set_fragment(None);
    let plain = url.username().is_empty() && url.password().is_none();
    let sent = plain && url.as_str().len() <= MAX_IMAGE_URL_BYTES;
    sent.then(|| url.into())
}

/// An [`ImageSource`] has a lower-case `http` or `https` scheme, or no scheme.
fn is_absolute(text: &str) -> bool {
    text.starts_with("http://") || text.starts_with("https://")
}

fn chapter_base(server: &ServerAddress, chapter: &ChapterId) -> Option<Url> {
    Url::parse(&format!("{server}{}/{chapter}/", endpoint::CHAPTERS)).ok()
}

/// `text` joined to `base`, when the result is something under it and not the base itself.
fn under(base: &Url, text: &str) -> Option<Url> {
    let url = base.join(text).ok()?;
    let rest = url.path().strip_prefix(base.path());
    let inside = url.origin() == base.origin() && rest.is_some_and(|rest| !rest.is_empty());
    inside.then_some(url)
}

#[cfg(test)]
mod tests {
    use super::under;
    use url::Url;

    fn joined(text: &str) -> Option<String> {
        let base = Url::parse("https://host.example/api/chapters/1/").expect("base");
        under(&base, text).map(Into::into)
    }

    #[test]
    fn what_is_under_the_base_is_kept() {
        let kept = joined("a/../x.png");
        let expected = "https://host.example/api/chapters/1/x.png";
        assert_eq!(kept.as_deref(), Some(expected));
    }

    // `ImageSource` refuses these too: the join is checked on its own.
    #[test]
    fn another_path_of_the_server_is_refused() {
        let outside = ["../2/x", "../1x/x", "..", "%2e%2e/2/x", "/x", "", "."];
        assert_eq!(outside.map(joined), [const { None }; 7]);
    }

    #[test]
    fn the_same_path_on_another_origin_is_refused() {
        let elsewhere = [
            "//evil.example/api/chapters/1/x.png",
            "\\\\evil.example/api/chapters/1/x.png",
            "https://host.example:8443/api/chapters/1/x.png",
            "http://host.example/api/chapters/1/x.png",
        ];
        assert_eq!(elsewhere.map(joined), [const { None }; 4]);
    }
}
