//! One fixture per block and span kind, for each of the three formats.

use crate::common::{blocks, line, paragraph, parse, run, text};
use gatuno_reader::domain::{Block, ListKind, Span, TextFormat, image_source, link_target};

const HTML: TextFormat = TextFormat::Html;
const MARKDOWN: TextFormat = TextFormat::Markdown;
const PLAIN: TextFormat = TextFormat::Plain;

fn first_span(list: &[Block]) -> Option<&Span> {
    match list.first() {
        Some(Block::Paragraph { spans }) => spans.first(),
        _ => None,
    }
}

fn heading(level: u8) -> Vec<Block> {
    vec![Block::Heading {
        level,
        spans: vec![text("Title")],
    }]
}

#[test]
fn headings_of_every_level() {
    for level in 1..=6_u8 {
        let hashes = "#".repeat(usize::from(level));
        assert_eq!(
            blocks(HTML, &format!("<h{level}>Title</h{level}>")),
            heading(level)
        );
        assert_eq!(blocks(MARKDOWN, &format!("{hashes} Title")), heading(level));
    }
}

#[test]
fn paragraphs() {
    assert_eq!(
        blocks(HTML, "<p>One</p><p>Two</p>"),
        vec![line("One"), line("Two")]
    );
    assert_eq!(
        blocks(MARKDOWN, "One\n\nTwo"),
        vec![line("One"), line("Two")]
    );
    assert_eq!(
        blocks(PLAIN, "One\n\n\nTwo\n"),
        vec![line("One"), line("Two")]
    );
}

fn list_of(kind: ListKind) -> Vec<Block> {
    let items = vec![vec![line("a")], vec![line("b")]];
    vec![Block::List { kind, items }]
}

#[test]
fn lists() {
    let bulleted = list_of(ListKind::Bulleted);
    let numbered = list_of(ListKind::Numbered);
    assert_eq!(blocks(HTML, "<ul><li>a</li><li>b</li></ul>"), bulleted);
    assert_eq!(blocks(HTML, "<ol><li>a<li>b</ol>"), numbered);
    assert_eq!(blocks(MARKDOWN, "- a\n- b"), bulleted);
    assert_eq!(blocks(MARKDOWN, "1. a\n2. b"), numbered);
}

#[test]
fn quotes() {
    let quote = vec![Block::Quote {
        blocks: vec![line("said")],
    }];
    assert_eq!(blocks(HTML, "<blockquote><p>said</p></blockquote>"), quote);
    assert_eq!(blocks(HTML, "<blockquote>said</blockquote>"), quote);
    assert_eq!(blocks(MARKDOWN, "> said"), quote);
}

#[test]
fn code_blocks_keep_whitespace() {
    let code = vec![Block::Code {
        text: "a  b\n  c".to_owned(),
    }];
    assert_eq!(blocks(HTML, "<pre>\na  b\n  c\n</pre>"), code);
    assert_eq!(blocks(HTML, "<pre><code>a  b\n  c</code></pre>"), code);
    assert_eq!(blocks(MARKDOWN, "```\na  b\n  c\n```"), code);
    assert_eq!(blocks(MARKDOWN, "    a  b\n      c"), code);
}

#[test]
fn rules() {
    let expected = vec![line("a"), Block::Rule, line("b")];
    assert_eq!(blocks(HTML, "<p>a</p><hr><p>b</p>"), expected);
    assert_eq!(blocks(MARKDOWN, "a\n\n---\n\nb"), expected);
}

fn image(source: &str) -> Vec<Block> {
    let alt = "A cat".to_owned();
    image_source(source)
        .map(|source| vec![Block::Image { source, alt }])
        .unwrap_or_default()
}

#[test]
fn images_hold_a_reference_and_alt() {
    assert_eq!(
        blocks(HTML, r#"<img src="https://h/c.png" alt="A cat">"#),
        image("https://h/c.png")
    );
    assert_eq!(
        blocks(MARKDOWN, "![A cat](https://h/c.png)"),
        image("https://h/c.png")
    );
    assert_eq!(
        blocks(MARKDOWN, "![A cat](pages/c.png)"),
        image("pages/c.png")
    );
}

#[test]
fn an_image_outside_the_allowlist_keeps_its_alt_text() {
    let html = r#"<img src="data:image/png;base64,AA" alt="A cat">"#;
    assert_eq!(blocks(HTML, html), vec![line("A cat")]);
    assert_eq!(
        blocks(MARKDOWN, "![A cat](file:///etc/passwd)"),
        vec![line("A cat")]
    );
}

#[test]
fn spans() {
    let styled = vec![paragraph(vec![
        text("a "),
        Span::Emphasis(vec![text("b")]),
        text(" "),
        Span::Strong(vec![text("c")]),
        text(" "),
        Span::Code("d  e".to_owned()),
    ])];
    assert_eq!(
        blocks(HTML, "<p>a <em>b</em> <b>c</b> <code>d  e</code></p>"),
        styled
    );
    assert_eq!(blocks(MARKDOWN, "a *b* **c** `d  e`"), styled);
}

#[test]
fn nested_spans() {
    let inner = Span::Strong(vec![Span::Emphasis(vec![text("x")])]);
    assert_eq!(
        blocks(HTML, "<strong><em>x</em></strong>"),
        vec![paragraph(vec![inner])]
    );
    assert_eq!(blocks(MARKDOWN, "***x***").len(), 1);
}

#[test]
fn line_breaks() {
    let broken = vec![paragraph(vec![text("a"), Span::LineBreak, text("b")])];
    assert_eq!(blocks(HTML, "<p>a<br>b</p>"), broken);
    assert_eq!(blocks(MARKDOWN, "a  \nb"), broken);
    assert_eq!(blocks(PLAIN, "a\nb"), broken);
}

#[test]
fn whitespace_collapses_outside_code() {
    assert_eq!(blocks(HTML, "<p>  a \n\t b  </p>"), vec![line("a b")]);
    assert_eq!(blocks(MARKDOWN, "a\nb"), vec![line("a b")]);
}

#[test]
fn links_keep_the_target_for_http_and_https() {
    for target in ["http://h/p", "https://h/p?q=1"] {
        let kept = link_target(target).expect("an allowed target");
        let expected = Span::Link {
            target: kept,
            spans: vec![text("go")],
        };
        let from_html = blocks(HTML, &format!("<a href=\"{target}\">go</a>"));
        let from_markdown = blocks(MARKDOWN, &format!("[go]({target})"));
        assert_eq!(first_span(&from_html), Some(&expected));
        assert_eq!(first_span(&from_markdown), Some(&expected));
    }
}

#[test]
fn links_with_another_scheme_keep_only_their_text() {
    for target in [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "java&#9;script:alert(1)",
        "mailto:a@b.c",
        "data:text/html,x",
        "file:///etc/passwd",
        "ftp://h",
        "/relative",
        "",
    ] {
        let html = format!("<a href=\"{target}\">go</a>");
        assert_eq!(blocks(HTML, &html), vec![line("go")], "{target}");
    }
    assert_eq!(
        blocks(MARKDOWN, "[go](javascript:alert(1))"),
        vec![line("go")]
    );
    assert_eq!(blocks(MARKDOWN, "[go](mailto:a@b.c)"), vec![line("go")]);
    assert_eq!(blocks(HTML, "<a name=\"x\">go</a>"), vec![line("go")]);
}

#[test]
fn elements_outside_the_model_are_dropped_and_their_text_kept() {
    let html = concat!(
        "<div onclick=\"x()\" style=\"color:red\"><p style=\"x\" onload=\"y()\">kept</p></div>",
        "<form action=\"/x\"><input value=\"v\"><span>form text</span></form>",
        "<script>alert('no')</script><style>p { color: red }</style>",
        "<iframe src=\"https://h\">fallback</iframe><title>t</title>",
        "<table><tr><td>one</td><td>two</td></tr></table>",
    );
    let expected = vec![line("kept"), line("form text"), line("one"), line("two")];
    assert_eq!(blocks(HTML, html), expected);
}

#[test]
fn script_and_style_text_is_dropped_wherever_they_are() {
    assert_eq!(
        blocks(HTML, "<p>a<script>b</script>c<style>d</style>e</p>"),
        vec![line("ace")]
    );
    assert!(blocks(HTML, "<script>x</script>").is_empty());
    assert!(blocks(HTML, "<script>never closed <p>x</p>").is_empty());
}

#[test]
fn raw_html_in_markdown_is_dropped() {
    let document = format!("{:?}", blocks(MARKDOWN, "<script>alert(1)</script>\n\nok"));
    assert!(!document.contains("alert"));
    assert_eq!(blocks(MARKDOWN, "a <b>b</b> <script>x</script>").len(), 1);
}

#[test]
fn html_blocks_in_markdown_lose_their_tags_and_keep_their_text() {
    assert_eq!(
        blocks(MARKDOWN, "<div>\nreadable\n</div>"),
        vec![line("readable")]
    );
    assert_eq!(
        blocks(MARKDOWN, "<div><b>x</b> y</div>\n\nafter"),
        vec![
            paragraph(vec![Span::Strong(vec![text("x")]), text(" y")]),
            line("after")
        ]
    );
    assert!(blocks(MARKDOWN, "<script>alert(1)</script>").is_empty());
    assert_eq!(
        blocks(MARKDOWN, "<style>p{}</style>\n\nok"),
        vec![line("ok")]
    );
}

#[test]
fn inline_html_in_markdown_keeps_text_except_raw_text_elements() {
    assert_eq!(blocks(MARKDOWN, "a <b>b</b> c"), vec![line("a b c")]);
    assert_eq!(
        blocks(MARKDOWN, "a <script>x</script> b"),
        vec![line("a b")]
    );
    assert_eq!(blocks(MARKDOWN, "a <STYLE>x</style> b"), vec![line("a b")]);
}

#[test]
fn malformed_input_gives_a_model() {
    for html in [
        "<p>unclosed <b>bold <i>both",
        "</p></div></b>text",
        "<<<>>><p<p>",
        "<a href=\"unterminated",
        "&bogus; &#xZZ; &#99999999999; &amp",
        "<li>no list<li>again</ul>",
        "<h1><p>x</h1>y</p>",
        "<b><i></b></i>",
    ] {
        assert!(parse(HTML, html).depth() <= 16, "{html}");
    }
}

#[test]
fn bad_entities_stay_text_and_unclosed_tags_close() {
    assert_eq!(
        blocks(HTML, "a &amp; b &lt; c &bogus;"),
        vec![line("a & b < c &bogus;")]
    );
    let expected = vec![paragraph(vec![
        text("x "),
        Span::Strong(vec![text("bold")]),
    ])];
    assert_eq!(blocks(HTML, "<p>x <b>bold"), expected);
}

#[test]
fn invalid_utf8_is_replaced() {
    let document = run(PLAIN, b"a\xff\xfeb").expect("under the limit");
    assert_eq!(document.blocks, vec![line("a\u{fffd}\u{fffd}b")]);
}

#[test]
fn empty_input_gives_an_empty_document() {
    for format in [HTML, MARKDOWN, PLAIN] {
        assert!(blocks(format, "").is_empty());
        assert!(blocks(format, " \n\t ").is_empty());
    }
}

#[test]
fn the_formats_give_the_same_model() {
    let from_html = blocks(
        HTML,
        "<h2>T</h2><p>a <em>b</em></p><ul><li>x</li></ul><blockquote>q</blockquote><hr>",
    );
    let from_markdown = blocks(MARKDOWN, "## T\n\na *b*\n\n- x\n\n> q\n\n---");
    assert_eq!(from_html, from_markdown);
}
