//! `UniFFI` bindings of the `gatuno-images` crate: the path request the Coil fetcher calls.
//!
//! Records, objects and error mapping go here and in no other file. No image bytes cross: the
//! answer is the path of a file. Pinning and removal are for Rust crates and are not exported.

use std::sync::Arc;

use gatuno_core::{BookId, ErrorCode};

use crate::gate::Gate;

/// The `images` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Images {
    inner: Arc<gatuno_images::Images>,
    gate: Gate,
}

/// The image asked for. A `source` is a path of the server or a full URL.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum ImageResource {
    /// The cover of a book.
    Cover {
        /// The book.
        book_id: BookId,
        /// Where the cover is now.
        source: String,
    },
    /// Any other image, such as an avatar or a banner.
    Url {
        /// Where the image is.
        source: String,
    },
}

/// Why there is no file for an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ImageError {
    /// The image is over the maximum size.
    #[error("image too large")]
    TooLarge,
    /// The response is not an image.
    #[error("not an image")]
    NotAnImage,
    /// The server could not be reached.
    #[error("unreachable")]
    Unreachable,
    /// There is no image: draw the fallback.
    #[error("no image")]
    Miss,
    /// The core refuses every command, or stopped while this one ran.
    #[error("refused")]
    Refused {
        /// The shared code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for ImageError {
    fn from(code: ErrorCode) -> Self {
        Self::Refused { code }
    }
}

impl From<gatuno_images::ImageError> for ImageError {
    fn from(error: gatuno_images::ImageError) -> Self {
        match error {
            gatuno_images::ImageError::TooLarge => Self::TooLarge,
            gatuno_images::ImageError::NotAnImage => Self::NotAnImage,
            gatuno_images::ImageError::Unreachable => Self::Unreachable,
            gatuno_images::ImageError::Miss => Self::Miss,
        }
    }
}

impl From<ImageResource> for gatuno_images::ImageResource {
    fn from(resource: ImageResource) -> Self {
        match resource {
            ImageResource::Cover { book_id, source } => Self::Cover { book_id, source },
            ImageResource::Url { source } => Self::Url { source },
        }
    }
}

impl Images {
    /// Builds the object over the crate's own.
    pub(crate) const fn over(gate: Gate, inner: Arc<gatuno_images::Images>) -> Self {
        Self { inner, gate }
    }

    /// The crate's object, for the crates built over it.
    pub(crate) fn inner(&self) -> Arc<gatuno_images::Images> {
        Arc::clone(&self.inner)
    }
}

#[uniffi::export]
impl Images {
    /// The path of the file of `resource`, downloaded when it is not stored. Cancelling the
    /// call stops a download that no other call waits for.
    ///
    /// # Errors
    ///
    /// [`ImageError`].
    pub async fn path(&self, resource: ImageResource) -> Result<String, ImageError> {
        let command = file_of(Arc::clone(&self.inner), resource.into());
        self.gate.run_cancellable(command).await
    }

    /// Waits until `resource`, whose [`Images::path`] just failed, may be asked for again: `true`
    /// when the server answers again, or the network of the device changed, after a request that
    /// got no answer. While the requests asked again keep failing, the wait grows. `true`, at
    /// once, when the file is stored by now. `false`, at once, for an image that was refused, and
    /// when the user changed or the core refuses commands. Cancelling the call ends the wait.
    pub async fn may_ask_again(&self, resource: ImageResource) -> bool {
        let waiting = again(Arc::clone(&self.inner), resource.into());
        self.gate.run_cancellable(waiting).await.unwrap_or(false)
    }
}

async fn again(
    images: Arc<gatuno_images::Images>,
    resource: gatuno_images::ImageResource,
) -> Result<bool, ErrorCode> {
    Ok(images.may_ask_again(resource).await)
}

async fn file_of(
    images: Arc<gatuno_images::Images>,
    resource: gatuno_images::ImageResource,
) -> Result<String, ImageError> {
    let path = images.path(resource).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
#[path = "images_tests.rs"]
mod tests;
