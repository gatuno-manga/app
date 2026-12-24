//! Properties: no input panics, and no model is deeper than the cap.

use crate::common::parse;
use gatuno_reader::domain::{MAX_DEPTH, TextFormat};
use proptest::prelude::*;

const FORMATS: [TextFormat; 3] = [TextFormat::Html, TextFormat::Markdown, TextFormat::Plain];

/// The pieces markup is made of, so inputs hit the paths that have a meaning.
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

fn shallow(input: &str) -> bool {
    FORMATS
        .iter()
        .all(|format| parse(*format, input).depth() <= MAX_DEPTH)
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
    fn deep_nesting_stays_shallow(
        levels in 0_usize..300,
        open in prop::sample::select(vec!["<blockquote>", "<ul><li>", "<b>", "> ", "- ", "<div><p>"]),
    ) {
        let input = format!("{}text", open.repeat(levels));
        prop_assert!(shallow(&input));
    }
}
