//! Markdown, through `pulldown-cmark`. Raw HTML in it is dropped.

use pulldown_cmark::{CodeBlockKind, Event as Item, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::domain::{Builder, Document, Event, Kind, ListKind, Opening};

/// The builder and the image being read: its source and the text inside it, which is the alt
/// text.
#[derive(Debug)]
struct Reading {
    builder: Builder,
    image: Option<(String, String)>,
}

pub(super) fn parse(text: &str) -> Document {
    let mut reading = Reading {
        builder: Builder::new(),
        image: None,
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
    let builder = &mut reading.builder;
    match item {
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
        Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented) => Opening::CodeBlock,
        Tag::List(start) => Opening::List(list_kind(*start)),
        Tag::Item => Opening::Item,
        Tag::Emphasis => Opening::Emphasis,
        Tag::Strong => Opening::Strong,
        Tag::Link { dest_url, .. } => Opening::Link(Some(dest_url)),
        _ => return None,
    })
}

fn list_kind(start: Option<u64>) -> ListKind {
    start.map_or(ListKind::Bulleted, |_| ListKind::Numbered)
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
