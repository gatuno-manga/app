//! The rules of a profile image upload: the two kinds and their size limits (`USER-C9`), and
//! the image type read from the first bytes of the file (`USER-G2`).

use crate::domain::error::UploadError;
use crate::domain::ports::FileRead;

/// The bytes in a megabyte, as the limits count them.
const MEGABYTE: u64 = 1_048_576;

/// How many first bytes of a file tell its image type.
pub const HEAD_BYTES: usize = 12;

/// The first bytes of a PNG and of a JPEG file.
const SIGNATURES: [(&[u8], ImageFormat); 2] = [
    (b"\x89PNG\r\n\x1a\n", ImageFormat::Png),
    (&[0xFF, 0xD8, 0xFF], ImageFormat::Jpeg),
];
const RIFF: &[u8] = b"RIFF";
const WEBP: &[u8] = b"WEBP";

/// Which profile image an upload replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKind {
    /// The avatar.
    Avatar,
    /// The banner.
    Banner,
}

impl ImageKind {
    /// The largest file of this kind, in megabytes: 5 for an avatar, 10 for a banner.
    #[must_use]
    pub const fn max_megabytes(self) -> u32 {
        match self {
            Self::Avatar => 5,
            Self::Banner => 10,
        }
    }

    /// The largest file of this kind, in bytes. A file of exactly this size is accepted.
    #[must_use]
    pub const fn max_bytes(self) -> u64 {
        match self {
            Self::Avatar => MEGABYTE.saturating_mul(5),
            Self::Banner => MEGABYTE.saturating_mul(10),
        }
    }
}

/// The image types an upload accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// PNG.
    Png,
    /// JPEG, whatever the file is called (`.jpg` or `.jpeg`).
    Jpeg,
    /// WebP.
    Webp,
}

impl ImageFormat {
    /// The type the first bytes of a file say it is; the file name plays no part. `None` for
    /// anything but a PNG, a JPEG or a WebP image.
    #[must_use]
    pub fn sniff(head: &[u8]) -> Option<Self> {
        SIGNATURES
            .iter()
            .find(|(signature, _)| head.starts_with(signature))
            .map(|(_, format)| *format)
            .or_else(|| is_webp(head).then_some(Self::Webp))
    }

    /// The media type of the format.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    /// The file name extension of the format, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }
}

/// A RIFF container whose form type is WebP: `RIFF`, four bytes of size, `WEBP`.
fn is_webp(head: &[u8]) -> bool {
    head.starts_with(RIFF) && head.get(8..12) == Some(WEBP)
}

/// An image that passed the checks, ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    /// Which profile image it replaces.
    pub kind: ImageKind,
    /// Its type, read from its first bytes.
    pub format: ImageFormat,
    /// The whole file.
    pub bytes: Vec<u8>,
}

/// Checks what was read of a file before anything is sent: the type first, from the first
/// bytes, then the size against the limit of the kind.
///
/// # Errors
/// [`UploadError::UnsupportedType`] or [`UploadError::TooLarge`] with the limit.
pub fn checked(kind: ImageKind, read: FileRead) -> Result<Upload, UploadError> {
    let format = ImageFormat::sniff(read.head()).ok_or(UploadError::UnsupportedType)?;
    match read {
        FileRead::Whole(bytes) => Ok(Upload {
            kind,
            format,
            bytes,
        }),
        FileRead::Over(_) => Err(UploadError::TooLarge {
            limit_megabytes: kind.max_megabytes(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::error::UploadError;
    use crate::domain::image::{ImageFormat, ImageKind, Upload, checked};
    use crate::domain::ports::FileRead;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
    const WEBP: &[u8] = b"RIFF\x24\x00\x00\x00WEBPVP8 ";

    #[test]
    fn the_first_bytes_tell_the_three_accepted_types() {
        assert_eq!(ImageFormat::sniff(PNG), Some(ImageFormat::Png));
        assert_eq!(ImageFormat::sniff(JPEG), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::sniff(WEBP), Some(ImageFormat::Webp));
    }

    #[test]
    fn anything_else_has_no_type() {
        let others: [&[u8]; 6] = [
            b"",
            b"just some text",
            b"GIF89a\x01\x00\x01\x00",
            b"RIFF\x24\x00\x00\x00WAVEfmt ",
            b"RIFF\x24\x00",
            b"\x89PNG",
        ];
        assert_eq!(others.map(ImageFormat::sniff), [None; 6]);
    }

    #[test]
    fn the_limits_are_five_and_ten_megabytes() {
        assert_eq!(ImageKind::Avatar.max_megabytes(), 5);
        assert_eq!(ImageKind::Avatar.max_bytes(), 5 * 1024 * 1024);
        assert_eq!(ImageKind::Banner.max_megabytes(), 10);
        assert_eq!(ImageKind::Banner.max_bytes(), 10 * 1024 * 1024);
    }

    #[test]
    fn a_whole_image_passes_with_its_type() {
        let upload = checked(ImageKind::Avatar, FileRead::Whole(JPEG.to_vec()));
        let expected = Upload {
            kind: ImageKind::Avatar,
            format: ImageFormat::Jpeg,
            bytes: JPEG.to_vec(),
        };
        assert_eq!(upload, Ok(expected));
    }

    #[test]
    fn an_image_over_the_limit_names_the_limit_of_its_kind() {
        let over = |kind| checked(kind, FileRead::Over(PNG.to_vec()));
        let limit = |limit_megabytes| Err(UploadError::TooLarge { limit_megabytes });
        assert_eq!(over(ImageKind::Avatar), limit(5));
        assert_eq!(over(ImageKind::Banner), limit(10));
    }

    #[test]
    fn the_type_is_checked_before_the_size() {
        let text = FileRead::Over(b"a very long text".to_vec());
        assert_eq!(
            checked(ImageKind::Banner, text),
            Err(UploadError::UnsupportedType)
        );
    }
}
