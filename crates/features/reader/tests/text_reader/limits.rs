//! Depth cap, size limit and bounded work.

use crate::common::{all_text, blocks, parse, run};
use std::time::{Duration, Instant};

use gatuno_reader::domain::{MAX_DEPTH, MAX_INPUT_BYTES, ParseError, TextFormat};

const HTML: TextFormat = TextFormat::Html;
const MARKDOWN: TextFormat = TextFormat::Markdown;
const PLAIN: TextFormat = TextFormat::Plain;

fn nested_quotes(levels: usize) -> String {
    let open = "<blockquote>".repeat(levels);
    let close = "</blockquote>".repeat(levels);
    format!("{open}deep{close}")
}

#[test]
fn quotes_nested_to_the_cap_keep_their_structure() {
    // 15 quotes leave the 16th level to the paragraph.
    let document = parse(HTML, &nested_quotes(MAX_DEPTH - 1));
    assert_eq!(document.depth(), MAX_DEPTH);
}

#[test]
fn nesting_past_the_cap_is_flattened_and_keeps_its_text() {
    for levels in [MAX_DEPTH, MAX_DEPTH + 1, 100, 50_000] {
        let document = parse(HTML, &nested_quotes(levels));
        assert_eq!(document.depth(), MAX_DEPTH, "{levels} levels");
        assert_eq!(all_text(&document.blocks), "deep");
    }
}

#[test]
fn markdown_quotes_are_capped_too() {
    let quotes = format!("{} deep", ">".repeat(500));
    let document = parse(MARKDOWN, &quotes);
    assert!(document.depth() <= MAX_DEPTH);
    assert_eq!(all_text(&document.blocks), "deep");
}

#[test]
fn markdown_lists_are_capped_too() {
    let lists: String = (0..200_usize)
        .flat_map(|level| ["  ".repeat(level), format!("- item{level}\n")])
        .collect();
    let document = parse(MARKDOWN, &lists);
    let text = all_text(&document.blocks);
    assert!(document.depth() <= MAX_DEPTH);
    assert!(text.contains("item0") && text.contains("item199"));
}

#[test]
fn lists_of_16_and_17_levels() {
    for levels in [16, 17] {
        let open = "<ul><li>".repeat(levels);
        let close = "</li></ul>".repeat(levels);
        let document = parse(HTML, &format!("{open}x{close}"));
        assert!(document.depth() <= MAX_DEPTH, "{levels}");
        assert_eq!(all_text(&document.blocks), "x");
    }
}

#[test]
fn inline_nesting_is_capped() {
    let open = "<b><i>".repeat(5_000);
    let close = "</i></b>".repeat(5_000);
    let document = parse(HTML, &format!("{open}x{close}"));
    assert_eq!(document.depth(), MAX_DEPTH);
    assert_eq!(all_text(&document.blocks), "x");
}

#[test]
fn an_input_of_the_limit_parses() {
    for format in [HTML, MARKDOWN, PLAIN] {
        assert!(run(format, &vec![b'a'; MAX_INPUT_BYTES]).is_ok());
    }
    assert_eq!(MAX_INPUT_BYTES, 2_097_152);
}

#[test]
fn an_input_one_byte_over_the_limit_is_refused() {
    for format in [HTML, MARKDOWN, PLAIN] {
        let result = run(format, &vec![b'a'; MAX_INPUT_BYTES + 1]);
        assert_eq!(result, Err(ParseError::TooLarge));
    }
}

#[test]
fn the_size_is_counted_in_bytes_before_decoding() {
    // Each invalid byte becomes a three-byte replacement character, and counts as one byte.
    assert!(run(PLAIN, &vec![0xff; MAX_INPUT_BYTES]).is_ok());
    assert!(run(PLAIN, &vec![0xff; MAX_INPUT_BYTES + 1]).is_err());
}

/// 100,000 flat `ul` and `blockquote` frames, then an end tag that closes nothing, many times:
/// each one must be answered without a walk over the open frames.
fn flat_frames_then_empty_ends() -> String {
    let towers = "<ul><blockquote>".repeat(50_000);
    let ends = "<p><div></p>".repeat(100_000);
    format!("{towers}{ends}")
}

#[test]
fn a_huge_input_of_pathological_shapes_finishes() {
    let size = MAX_INPUT_BYTES;
    let shapes = [
        ("<b>".repeat(size / 3), HTML),
        ("</i>".repeat(size / 4), HTML),
        ("<p>".repeat(size / 3), HTML),
        ("<li>".repeat(size / 4), HTML),
        ("<".repeat(size), HTML),
        ("&amp".repeat(size / 4), HTML),
        ("*".repeat(size), MARKDOWN),
        ("[".repeat(size), MARKDOWN),
        ("> ".repeat(size / 2), MARKDOWN),
        ("- ".repeat(size / 2), MARKDOWN),
        ("\n".repeat(size), PLAIN),
        ("a\n".repeat(size / 2), PLAIN),
        (flat_frames_then_empty_ends(), HTML),
    ];
    for (input, format) in shapes {
        let started = Instant::now();
        assert!(parse(format, &input).depth() <= MAX_DEPTH);
        assert!(started.elapsed() < Duration::from_secs(60), "{format:?}");
    }
}

#[test]
fn flattened_text_is_not_lost_in_a_huge_quote_tower() {
    let tower = nested_quotes(60_000);
    assert_eq!(all_text(&blocks(HTML, &tower)), "deep");
}
