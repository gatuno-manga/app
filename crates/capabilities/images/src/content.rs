//! Whether a response is an image.

/// The type the server's storage gives a raw upload with an unknown extension.
const UNTYPED: &str = "application/octet-stream";

/// An `image/*` type is one. With no type, or [`UNTYPED`], the first bytes decide.
#[must_use]
pub fn is_image(content_type: Option<&str>, body: &[u8]) -> bool {
    let essence = content_type
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase());
    match essence.as_deref() {
        None | Some(UNTYPED) => has_signature(body),
        Some(other) => other.starts_with("image/") && !body.is_empty(),
    }
}

/// Whether the bytes start as a JPEG, PNG, GIF, WebP or AVIF file.
fn has_signature(body: &[u8]) -> bool {
    const PREFIXES: [&[u8]; 4] = [b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n", b"GIF87a", b"GIF89a"];
    let webp = body.starts_with(b"RIFF") && body.get(8..12) == Some(b"WEBP");
    let avif = matches!(body.get(4..12), Some(b"ftypavif" | b"ftypavis"));
    webp || avif || PREFIXES.iter().any(|prefix| body.starts_with(prefix))
}
