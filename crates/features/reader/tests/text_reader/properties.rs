//! Properties: no input panics, and no model is deeper than the cap.

use crate::common::{parse, references};
use gatuno_core::{ChapterId, ServerAddress};
use gatuno_reader::adapters::image_url;
use gatuno_reader::domain::{ImageSource, LinkTarget, MAX_DEPTH, TextFormat};
use proptest::prelude::*;

const FORMATS: [TextFormat; 3] = [TextFormat::Html, TextFormat::Markdown, TextFormat::Plain];

/// The pieces markup is made of, so inputs hit the paths that have a meaning.
const TARGETS: [&str; 16] = [
    "http://h/p",
    "HTTPS://h",
    "https:h",
    "javascript:x",
    "\u{1}file:///x",
    "file :x",
    "/etc/passwd",
    "../x",
    "a/../../x",
    "content://x",
    "intent:x",
    "//host",
    "ht\ttp://x",
    "&#106;avascript:x",
    "img/1.png",
    "%2e%2e/x",
];

const PIECES: [&str; 22] = [
    "<",
    ">",
    "</",
    "/>",
    "<blockquote>",
    "<ul><li>",
    "<b>",
    "<a href=\"http://h\">",
    "<script>",
    "&amp;",
    "&#",
    "> ",
    "- ",
    "1. ",
    "# ",
    "```",
    "**",
    "[a](b)",
    "![a](b)",
    "\n\n",
    "\n",
    "  ",
];

fn markup() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(PIECES.to_vec()).prop_map(str::to_owned),
        "\\PC{0,8}"
    ];
    prop::collection::vec(piece, 0..400).prop_map(|parts| parts.concat())
}

/// Links and images whose targets are the hostile and the plain ones, in each format.
fn markup_with_references() -> impl Strategy<Value = String> {
    let target = prop_oneof![
        prop::sample::select(TARGETS.to_vec()).prop_map(str::to_owned),
        "\\PC{0,12}",
    ];
    let shape = prop::sample::select(vec![
        "<a href=\"{}\">t</a>",
        "<img src=\"{}\" alt=\"a\">",
        "[t]({})",
        "![a]({})",
    ]);
    prop::collection::vec((shape, target), 1..8).prop_map(|parts| {
        parts
            .iter()
            .map(|(shape, target)| shape.replace("{}", &target.replace('"', "")))
            .collect::<Vec<_>>()
            .join("\n\n")
    })
}

fn shallow(input: &str) -> bool {
    FORMATS
        .iter()
        .all(|format| parse(*format, input).depth() <= MAX_DEPTH)
}

/// Whether every reference of the parsed document is one the allowlist makes: a link is an
/// `http://` or `https://` URL, an image source passes the check the parser enforces and is
/// already normalised.
fn references_allowed(input: &str) -> bool {
    FORMATS.iter().all(|format| {
        let found = references(&parse(*format, input).blocks);
        found.iter().all(|reference| reference_allowed(reference))
    })
}

fn reference_allowed(reference: &str) -> bool {
    match reference.split_once(':') {
        Some(("link", url)) => {
            (url.starts_with("http://") || url.starts_with("https://"))
                && LinkTarget::new(url).is_ok_and(|kept| kept.as_str() == url)
        }
        Some(("image", source)) => {
            ImageSource::new(source).is_ok_and(|kept| kept.as_str() == source)
        }
        _ => false,
    }
}

const HOST: &str = "https://host.example/api";
const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";

/// Whether `reference` resolves to nothing, or to a URL that is under the chapter unless the
/// reference named a host itself.
fn stays_under_its_chapter(reference: &str) -> bool {
    let Ok(source) = ImageSource::new(reference) else {
        return true;
    };
    let (Ok(server), Ok(chapter)) = (ServerAddress::new(HOST), ChapterId::new(CHAPTER)) else {
        return false;
    };
    let base = format!("{HOST}/chapters/{CHAPTER}/");
    let names_a_host = ["http://", "https://"]
        .iter()
        .any(|scheme| source.as_str().starts_with(scheme));
    image_url(&server, &chapter, &source).is_none_or(|url| names_a_host || url.starts_with(&base))
}

/// References made of the pieces that mean something to a URL parser or a path normaliser.
fn references_with_meaning() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        ".", "..", "/", "\\", ";", ":", "@", "?", "#", "%2e", "%2f", "%5c", "%25", "%3b", "%20",
        "a", "//", "\t", " ", "\u{ff0e}", "\u{ff0f}", "\u{2025}",
    ]);
    prop::collection::vec(piece, 1..12).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_text_never_panics_and_stays_shallow(input in any::<String>()) {
        prop_assert!(shallow(&input));
    }

    #[test]
    fn arbitrary_bytes_never_panic_and_stay_shallow(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
        let input = String::from_utf8_lossy(&bytes).into_owned();
        prop_assert!(shallow(&input));
    }

    #[test]
    fn markup_never_panics_and_stays_shallow(input in markup()) {
        prop_assert!(shallow(&input));
    }

    #[test]
    fn every_reference_of_a_document_is_allowed(input in markup_with_references()) {
        prop_assert!(references_allowed(&input));
    }

    #[test]
    fn every_reference_of_arbitrary_text_is_allowed(input in any::<String>()) {
        prop_assert!(references_allowed(&input));
    }

    #[test]
    fn no_relative_reference_leaves_its_chapter(reference in references_with_meaning()) {
        prop_assert!(stays_under_its_chapter(&reference));
    }

    #[test]
    fn deep_nesting_stays_shallow(
        levels in 0_usize..300,
        open in prop::sample::select(vec!["<blockquote>", "<ul><li>", "<b>", "> ", "- ", "<div><p>"]),
    ) {
        let input = format!("{}text", open.repeat(levels));
        prop_assert!(shallow(&input));
    }
}
