//! Markdown, through `pulldown-cmark`. Raw HTML in it is dropped.

use pulldown_cmark::{CodeBlockKind, Event as Item, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::adapters::html;
use crate::domain::{Builder, Document, Event, Kind, ListKind, ListStart, Opening};

/// The builder and the image being read: its source and the text inside it, which is the alt
/// text.
#[derive(Debug)]
struct Reading {
    builder: Builder,
    image: Option<(String, String)>,
    /// The lines of the HTML block being read.
    html: Option<String>,
    /// The raw-text element whose inline HTML is open: its text is dropped.
    skipping: Option<String>,
}

pub(super) fn parse(text: &str) -> Document {
    let mut reading = Reading {
        builder: Builder::new(),
        image: None,
        html: None,
        skipping: None,
    };
    for item in Parser::new_ext(text, Options::empty()) {
        feed(&mut reading, item);
    }
    reading.builder.finish()
}

fn feed(reading: &mut Reading, item: Item<'_>) {
    if reading.image.is_some() {
        in_image(reading, item);
    } else {
        outside(reading, item);
    }
}

fn in_image(reading: &mut Reading, item: Item<'_>) {
    match item {
        Item::Text(part) | Item::Code(part) => add_alt(reading, &part),
        Item::SoftBreak | Item::HardBreak => add_alt(reading, " "),
        Item::End(TagEnd::Image) => finish_image(reading),
        _ => {}
    }
}

fn add_alt(reading: &mut Reading, text: &str) {
    if let Some((_, alt)) = reading.image.as_mut() {
        alt.push_str(text);
    }
}

fn finish_image(reading: &mut Reading) {
    if let Some((source, alt)) = reading.image.take() {
        reading.builder.push(Event::Image {
            source: &source,
            alt: &alt,
        });
    }
}

fn outside(reading: &mut Reading, item: Item<'_>) {
    if reading.skipping.is_some() {
        return skip(reading, &item);
    }
    let builder = &mut reading.builder;
    match item {
        Item::Start(Tag::HtmlBlock) => reading.html = Some(String::new()),
        Item::Html(part) => add_html(reading, &part),
        Item::End(TagEnd::HtmlBlock) => flush_html(reading),
        Item::InlineHtml(part) => inline_html(reading, &part),
        Item::Start(Tag::Image { dest_url, .. }) => {
            reading.image = Some((dest_url.into_string(), String::new()));
        }
        Item::Start(tag) => builder.push(opening(&tag).map_or(Event::Boundary, Event::Begin)),
        Item::End(tag) => builder.push(closing(tag).map_or(Event::Boundary, Event::End)),
        Item::Text(part) => builder.push(Event::Text(&part)),
        Item::Code(part) => code_span(builder, &part),
        Item::SoftBreak => builder.push(Event::Text(" ")),
        Item::HardBreak => builder.push(Event::LineBreak),
        Item::Rule => builder.push(Event::Rule),
        _ => {}
    }
}

fn add_html(reading: &mut Reading, text: &str) {
    if let Some(html) = reading.html.as_mut() {
        html.push_str(text);
    }
}

/// An HTML block is read as HTML: its tags are dropped and its readable text kept.
fn flush_html(reading: &mut Reading) {
    let Some(html) = reading.html.take() else {
        return;
    };
    reading.builder.push(Event::Boundary);
    let builder = std::mem::take(&mut reading.builder);
    reading.builder = html::feed(builder, &html);
}

/// Inline HTML adds nothing but a raw-text element: `<script>` hides what follows it, up to its
/// end tag.
fn inline_html(reading: &mut Reading, tag: &str) {
    let name = tag_name(tag);
    if !tag.starts_with("</") && html::is_raw(&name) {
        reading.skipping = Some(name);
    }
}

fn tag_name(tag: &str) -> String {
    tag.trim_start_matches(['<', '/'])
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Inside a raw-text element: drops everything up to its end tag.
fn skip(reading: &mut Reading, item: &Item<'_>) {
    let name = reading.skipping.clone().unwrap_or_default();
    let ends =
        matches!(item, Item::InlineHtml(tag) if tag.starts_with("</") && tag_name(tag) == name);
    if ends {
        reading.skipping = None;
    }
}

fn code_span(builder: &mut Builder, text: &str) {
    builder.push(Event::Begin(Opening::CodeSpan));
    builder.push(Event::Text(text));
    builder.push(Event::End(Kind::CodeSpan));
}

fn opening<'src>(tag: &'src Tag<'_>) -> Option<Opening<'src>> {
    Some(match tag {
        Tag::Paragraph => Opening::Paragraph,
        Tag::Heading { level, .. } => Opening::Heading(heading(*level)),
        Tag::BlockQuote(_) => Opening::Quote,
        Tag::CodeBlock(kind) => Opening::CodeBlock(language(kind)),
        Tag::List(start) => Opening::List(list_kind(*start)),
        Tag::Item => Opening::Item,
        Tag::Emphasis => Opening::Emphasis,
        Tag::Strong => Opening::Strong,
        Tag::Link { dest_url, .. } => Opening::Link(Some(dest_url)),
        _ => return None,
    })
}

fn list_kind(start: Option<u64>) -> ListKind {
    let numbered = |start| ListKind::Numbered(ListStart::new(i64::try_from(start).unwrap_or(1)));
    start.map_or(ListKind::Bulleted, numbered)
}

/// The first word of the info string of a fence.
fn language<'src>(kind: &'src CodeBlockKind<'_>) -> Option<&'src str> {
    match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next(),
        CodeBlockKind::Indented => None,
    }
}

const fn closing(tag: TagEnd) -> Option<Kind> {
    Some(match tag {
        TagEnd::Paragraph => Kind::Paragraph,
        TagEnd::Heading(_) => Kind::Heading,
        TagEnd::BlockQuote(_) => Kind::Quote,
        TagEnd::CodeBlock => Kind::CodeBlock,
        TagEnd::List(_) => Kind::List,
        TagEnd::Item => Kind::Item,
        TagEnd::Emphasis => Kind::Emphasis,
        TagEnd::Strong => Kind::Strong,
        TagEnd::Link => Kind::Link,
        _ => return None,
    })
}

const fn heading(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}
