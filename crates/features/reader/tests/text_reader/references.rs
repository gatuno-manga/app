//! The allowlist of link targets and image sources.

use crate::common::{blocks, line};
use gatuno_reader::domain::{
    Block, ImageSource, LinkTarget, TextFormat, image_source, link_target,
};

const HTML: TextFormat = TextFormat::Html;
const MARKDOWN: TextFormat = TextFormat::Markdown;

#[test]
fn a_link_keeps_only_http_and_https_urls() {
    for allowed in ["http://a.b/c", " HTTPS://a.b ", "https://a.b?x=1#y"] {
        assert!(link_target(allowed).is_some(), "{allowed}");
    }
    for denied in [
        "\u{1}file:///data/x",
        "file :x",
        "/etc/passwd",
        "../x",
        "content://x",
        "intent:x",
        "JaVaScript:x",
        "javascript:x",
        "//host",
        "mailto:a@b.c",
        "data:text/html,x",
        "https:x",
        "a.b/c",
        "relative",
        "",
        "   ",
    ] {
        assert!(link_target(denied).is_none(), "{denied:?}");
    }
}

#[test]
fn a_link_the_rule_refuses_keeps_its_words_as_plain_text() {
    for refused in [
        "https://ana@a.example/",
        "https://a.example/a b",
        "https://a.example/\u{202e}gpj",
    ] {
        let found = blocks(MARKDOWN, &format!("[see](<{refused}>)"));
        assert_eq!(found, blocks(MARKDOWN, "see"), "{refused:?}");
    }
    let html = blocks(HTML, "<p><a href=\"ht\ttp://a.example\">see</a></p>");
    assert_eq!(html, blocks(HTML, "<p>see</p>"));
}

#[test]
fn the_stored_value_is_the_normalised_one() {
    let target = LinkTarget::new("  http://x\n ").expect("allowed");
    assert_eq!(target.as_str(), "http://x");
    let upper = LinkTarget::new("HTTPS://X/Y").expect("allowed");
    assert_eq!(upper.as_str(), "https://X/Y");
    let source = ImageSource::new("\u{2} im\tg/1.png\r\n").expect("allowed");
    assert_eq!(source.as_str(), "img/1.png");
}

const DENIED_IMAGES: [&str; 15] = [
    "\u{1}file:///data/x",
    "file :x",
    "file:///x",
    "/etc/passwd",
    "\\windows\\x",
    "../x",
    "a/../x",
    "a/%2E%2e/x",
    "content://x",
    "intent:x",
    "JaVaScript:x",
    "//host",
    "data:image/png;base64,AAAA",
    "x:y",
    "",
];

#[test]
fn an_image_keeps_http_https_and_plain_relative_references() {
    for allowed in [
        "http://a.b/i.png",
        "https://a.b/i.png",
        "img/1.png",
        "1.png",
        "a?b:c",
        "a/b:c",
    ] {
        assert!(image_source(allowed).is_some(), "{allowed}");
    }
    for denied in DENIED_IMAGES {
        assert!(image_source(denied).is_none(), "{denied:?}");
    }
    let long_prefix = format!("{}:file:///x", "a".repeat(60));
    assert!(image_source(&long_prefix).is_none());
}

const HOSTILE_ESCAPES: [&str; 29] = [
    "..;/x.png",
    "a/..;x=1/y.png",
    "%252e%252e/x",
    "a%252fb.png",
    "file%3A//x",
    "file%3a//x",
    "%2e%2e/x",
    "a%2Fb.png",
    "a%5Cb.png",
    "a%00b.png",
    "a%0ab.png",
    "a%7fb.png",
    "100%.png",
    "a%zzb.png",
    "a%2",
    "..%3b/x",
    "..%3B/x",
    ".%2e/x",
    "a/.%2E/x",
    "%E0%80",
    "a%E0%80b.png",
    "a%C3.png",
    "a%FF.png",
    "\\\\host\\share\\i.png",
    "a\\..\\b.png",
    "a?x=1%00",
    "a?x=%zz",
    "a#%0a",
    "%2f%2fhost/x.png",
];

#[test]
fn a_relative_image_reference_with_a_hostile_escape_is_denied() {
    for denied in HOSTILE_ESCAPES {
        assert!(image_source(denied).is_none(), "{denied:?}");
    }
}

#[test]
fn an_encoded_space_and_other_plain_escapes_stay_legal() {
    for allowed in [
        "a/b%20c.png",
        "images/1.png",
        "%C3%A9.png",
        "a;b/c.png",
        "a/.hidden",
        "x.png?sig=a%2Fb",
        "x.png?p=100%25",
        "x.png?u=http%3A%2F%2Fh",
        "x.png#a%2F..%2Fb",
        "a%3Fb.png",
        "a%23b.png",
    ] {
        let source = image_source(allowed).expect(allowed);
        assert_eq!(source.as_str(), allowed, "the value is never decoded");
    }
}

#[test]
fn entity_and_tab_tricks_do_not_pass_in_a_document() {
    let tricks = [
        "<a href=\"&#106;avascript:alert(1)\">go</a>",
        "<a href=\"java&#9;script:alert(1)\">go</a>",
        "<a href=\"\u{1}file:///x\">go</a>",
    ];
    for html in tricks {
        assert_eq!(blocks(HTML, html), vec![line("go")], "{html:?}");
    }
    assert_eq!(
        blocks(MARKDOWN, "[go](&#106;avascript:alert(1))"),
        vec![line("go")]
    );
}

#[test]
fn a_tab_inside_the_scheme_is_normalised_in_the_document() {
    let found = blocks(HTML, "<img src=\"ht\ttp://x/i.png\" alt=\"a\">");
    let expected = image_source("http://x/i.png").map(|source| Block::Image {
        source,
        alt: "a".to_owned(),
    });
    assert_eq!(found.first(), expected.as_ref());
}

#[test]
fn an_image_with_a_denied_source_keeps_its_alt_text() {
    for source in ["/etc/passwd", "../x", "file:///x", "content://x"] {
        let found = blocks(HTML, &format!("<img src=\"{source}\" alt=\"alt\">"));
        assert_eq!(found, vec![line("alt")], "{source}");
    }
}
