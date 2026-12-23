//! The `multipart/form-data` body of an upload: one part named `file` (`USER-C10`).

use crate::domain::{ImageKind, Upload};

/// The start of every boundary. A number follows it, chosen so that the boundary does not
/// occur in the file.
const BOUNDARY_STEM: &str = "gatuno-upload-boundary-";

/// A request body and the `Content-Type` that describes it.
#[derive(Debug)]
pub(super) struct Form {
    pub(super) content_type: String,
    pub(super) body: Vec<u8>,
}

/// The form of an upload. The file name is made from the kind and the type read from the
/// bytes, never from the name the file had on the device.
pub(super) fn form(upload: &Upload) -> Form {
    let boundary = boundary_for(&upload.bytes);
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"{}.{}\"\r\nContent-Type: {}\r\n\r\n",
        stem(upload.kind),
        upload.format.extension(),
        upload.format.media_type(),
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    Form {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        body: [head.as_bytes(), &upload.bytes, tail.as_bytes()].concat(),
    }
}

const fn stem(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::Avatar => "avatar",
        ImageKind::Banner => "banner",
    }
}

/// The first boundary that the file does not contain.
fn boundary_for(bytes: &[u8]) -> String {
    (0..=u32::MAX)
        .map(|number| format!("{BOUNDARY_STEM}{number}"))
        .find(|boundary| !contains(bytes, boundary.as_bytes()))
        .unwrap_or_else(|| BOUNDARY_STEM.to_owned())
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::{BOUNDARY_STEM, form};
    use crate::domain::{ImageFormat, ImageKind, Upload};

    fn upload(kind: ImageKind, format: ImageFormat, bytes: &[u8]) -> Upload {
        Upload {
            kind,
            format,
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn the_body_is_one_part_named_file_with_the_type_of_the_bytes() {
        let built = form(&upload(ImageKind::Avatar, ImageFormat::Png, b"pixels"));
        let expected = "--gatuno-upload-boundary-0\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"avatar.png\"\r\n\
             Content-Type: image/png\r\n\r\npixels\r\n--gatuno-upload-boundary-0--\r\n";
        assert_eq!(String::from_utf8(built.body).unwrap(), expected);
        assert_eq!(
            built.content_type,
            "multipart/form-data; boundary=gatuno-upload-boundary-0"
        );
    }

    #[test]
    fn the_file_name_follows_the_kind_and_the_type() {
        let built = form(&upload(ImageKind::Banner, ImageFormat::Jpeg, b"pixels"));
        let text = String::from_utf8(built.body).unwrap();
        assert!(text.contains("filename=\"banner.jpg\"\r\nContent-Type: image/jpeg\r\n"));
    }

    #[test]
    fn a_file_that_holds_a_boundary_gets_another_one() {
        let hostile = format!("x\r\n--{BOUNDARY_STEM}0--\r\n{BOUNDARY_STEM}1");
        let built = form(&upload(
            ImageKind::Avatar,
            ImageFormat::Webp,
            hostile.as_bytes(),
        ));
        assert_eq!(
            built.content_type,
            "multipart/form-data; boundary=gatuno-upload-boundary-2"
        );
    }
}
