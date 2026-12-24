//! HTML, through the tokenizer of `html5ever`.
//!
//! Only the tokenizer runs, not the tree builder: a chapter is a fragment, and a tree of
//! 2 MiB of nested tags is memory the model does not need. The adapter keeps its own stack of
//! the open tags it maps to the model, so a closing tag closes what is inside it, and a stray
//! one is ignored. Everything else is dropped except its text; `script`, `style` and the other
//! raw-text elements lose their text too.

use std::cell::RefCell;

use html5ever::TokenizerResult;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};

use crate::domain::{Builder, Document, Event, Kind, ListKind, Opening};

/// The tags the adapter tracks, so an end tag knows what it closes.
const TRACKED: [&str; 27] = [
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "blockquote",
    "ul",
    "ol",
    "menu",
    "dir",
    "li",
    "pre",
    "em",
    "i",
    "cite",
    "dfn",
    "var",
    "strong",
    "b",
    "code",
    "kbd",
    "samp",
    "tt",
    "a",
    "q",
];

/// Elements that end the paragraph being written, before and after.
const BOUNDARY: [&str; 33] = [
    "div",
    "section",
    "article",
    "header",
    "footer",
    "aside",
    "nav",
    "main",
    "figure",
    "figcaption",
    "table",
    "tr",
    "td",
    "th",
    "thead",
    "tbody",
    "tfoot",
    "caption",
    "dl",
    "dd",
    "dt",
    "details",
    "summary",
    "address",
    "fieldset",
    "form",
    "body",
    "html",
    "center",
    "hgroup",
    "legend",
    "option",
    "optgroup",
];

/// Elements whose content is not text of the chapter.
const RAW: [(&str, RawKind); 8] = [
    ("script", RawKind::ScriptData),
    ("style", RawKind::Rawtext),
    ("iframe", RawKind::Rawtext),
    ("noembed", RawKind::Rawtext),
    ("noframes", RawKind::Rawtext),
    ("xmp", RawKind::Rawtext),
    ("title", RawKind::Rcdata),
    ("textarea", RawKind::Rcdata),
];

pub(super) fn parse(text: &str) -> Document {
    feed(Builder::new(), text).finish()
}

/// Reads `text` as HTML into `builder` and gives it back, with every tag the text left open
/// closed. Markdown uses it for its HTML blocks.
pub(super) fn feed(builder: Builder, text: &str) -> Builder {
    let sink = Sink {
        state: RefCell::new(State {
            builder,
            ..State::default()
        }),
    };
    let tokenizer = Tokenizer::new(sink, TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(text));
    while !matches!(tokenizer.feed(&input), TokenizerResult::Done) {}
    tokenizer.end();
    let mut state = tokenizer.sink.state.into_inner();
    while !pop_one(&mut state, usize::MAX) {}
    state.builder
}

/// Whether an element of this name has content that is not text of the chapter.
pub(super) fn is_raw(name: &str) -> bool {
    RAW.iter().any(|(raw_name, _)| *raw_name == name)
}

#[derive(Debug, Default)]
struct Sink {
    state: RefCell<State>,
}

/// What the text tokens mean now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Reading,
    /// Inside raw text that is dropped, until its end tag.
    Skipping,
    /// Right after a `pre` start tag: one leading newline is not part of it.
    AfterPre,
}

#[derive(Debug, Default)]
struct State {
    builder: Builder,
    /// The open tracked tags: index in [`TRACKED`] and what the builder was told to open.
    open: Vec<(usize, Kind)>,
    counts: [usize; TRACKED.len()],
    mode: Mode,
    /// Open `pre` elements.
    pre: usize,
}

impl TokenSink for Sink {
    type Handle = ();

    fn process_token(&self, token: Token, _line_number: u64) -> TokenSinkResult<()> {
        let mut state = self.state.borrow_mut();
        match token {
            Token::TagToken(tag) => handle_tag(&mut state, &tag),
            Token::CharacterTokens(text) => handle_text(&mut state, &text),
            _ => TokenSinkResult::Continue,
        }
    }
}

fn handle_text(state: &mut State, text: &str) -> TokenSinkResult<()> {
    let text = match state.mode {
        Mode::Skipping => return TokenSinkResult::Continue,
        Mode::AfterPre => text.strip_prefix('\n').unwrap_or(text),
        Mode::Reading => text,
    };
    state.mode = Mode::Reading;
    state.builder.push(Event::Text(text));
    TokenSinkResult::Continue
}

fn handle_tag(state: &mut State, tag: &Tag) -> TokenSinkResult<()> {
    match (tag.kind, state.mode) {
        (TagKind::EndTag, _) => end_tag(state, &tag.name),
        (TagKind::StartTag, Mode::Skipping) => TokenSinkResult::Continue,
        (TagKind::StartTag, _) => start_tag(state, tag),
    }
}

fn start_tag(state: &mut State, tag: &Tag) -> TokenSinkResult<()> {
    let name: &str = &tag.name;
    state.mode = Mode::Reading;
    if let Some((_, raw)) = RAW.iter().find(|(raw_name, _)| *raw_name == name) {
        state.mode = Mode::Skipping;
        return TokenSinkResult::RawData(*raw);
    }
    match opening(state.pre, name, tag) {
        Some(found) => open_tag(state, name, found),
        None => other_tag(state, name, tag),
    }
    TokenSinkResult::Continue
}

fn open_tag(state: &mut State, name: &str, found: Opening<'_>) {
    track(state, name, found);
    if found == Opening::CodeBlock {
        state.pre = state.pre.saturating_add(1);
        state.mode = Mode::AfterPre;
    }
    state.builder.push(Event::Begin(found));
}

fn track(state: &mut State, name: &str, found: Opening<'_>) {
    let Some(index) = TRACKED.iter().position(|tracked| *tracked == name) else {
        return;
    };
    if let Some(count) = state.counts.get_mut(index) {
        *count = count.saturating_add(1);
    }
    state.open.push((index, kind_of(found)));
}

fn other_tag(state: &mut State, name: &str, tag: &Tag) {
    match name {
        "br" => state.builder.push(Event::LineBreak),
        "hr" => state.builder.push(Event::Rule),
        "img" => state.builder.push(Event::Image {
            source: attribute(tag, "src"),
            alt: attribute(tag, "alt"),
        }),
        _ if BOUNDARY.contains(&name) => state.builder.push(Event::Boundary),
        _ => {}
    }
}

/// What the tag opens, when it is one the model has. Inside a `pre` the inline ones are
/// plain text.
fn opening<'src>(pre: usize, name: &str, tag: &'src Tag) -> Option<Opening<'src>> {
    block_opening(name).or_else(|| inline_opening(name, tag).filter(|_| pre == 0))
}

fn block_opening(name: &str) -> Option<Opening<'static>> {
    Some(match name {
        "h1" => Opening::Heading(1),
        "h2" => Opening::Heading(2),
        "h3" => Opening::Heading(3),
        "h4" => Opening::Heading(4),
        "h5" => Opening::Heading(5),
        "h6" => Opening::Heading(6),
        "p" => Opening::Paragraph,
        "blockquote" => Opening::Quote,
        "ul" | "menu" | "dir" => Opening::List(ListKind::Bulleted),
        "ol" => Opening::List(ListKind::Numbered),
        "li" => Opening::Item,
        "pre" => Opening::CodeBlock,
        _ => return None,
    })
}

fn inline_opening<'src>(name: &str, tag: &'src Tag) -> Option<Opening<'src>> {
    Some(match name {
        "em" | "i" | "cite" | "dfn" | "var" => Opening::Emphasis,
        "strong" | "b" => Opening::Strong,
        "code" | "kbd" | "samp" | "tt" => Opening::CodeSpan,
        "a" => Opening::Link(Some(attribute(tag, "href"))),
        _ => return None,
    })
}

fn end_tag(state: &mut State, name: &str) -> TokenSinkResult<()> {
    state.mode = Mode::Reading;
    match TRACKED.iter().position(|tracked| *tracked == name) {
        Some(index) => close_tag(state, index),
        None => boundary_end(state, name),
    }
    TokenSinkResult::Continue
}

fn boundary_end(state: &mut State, name: &str) {
    if BOUNDARY.contains(&name) {
        state.builder.push(Event::Boundary);
    }
}

/// Closes the open tag at `index` and everything opened inside it; an end tag with no open
/// tag of its name does nothing.
fn close_tag(state: &mut State, index: usize) {
    let is_open = state.counts.get(index).is_some_and(|count| *count > 0);
    while is_open && !pop_one(state, index) {}
}

/// Closes the innermost open tag; true when it was the one at `index`, or none is open.
fn pop_one(state: &mut State, index: usize) -> bool {
    let Some((open, kind)) = state.open.pop() else {
        return true;
    };
    if let Some(count) = state.counts.get_mut(open) {
        *count = count.saturating_sub(1);
    }
    if kind == Kind::CodeBlock {
        state.pre = state.pre.saturating_sub(1);
    }
    state.builder.push(Event::End(kind));
    open == index
}

const fn kind_of(found: Opening<'_>) -> Kind {
    match found {
        Opening::Quote => Kind::Quote,
        Opening::List(_) => Kind::List,
        Opening::Item => Kind::Item,
        Opening::Heading(_) => Kind::Heading,
        Opening::Paragraph => Kind::Paragraph,
        Opening::CodeBlock => Kind::CodeBlock,
        Opening::Emphasis => Kind::Emphasis,
        Opening::Strong => Kind::Strong,
        Opening::CodeSpan => Kind::CodeSpan,
        Opening::Link(_) => Kind::Link,
    }
}

/// The value of attribute `name`, empty when the tag has none.
fn attribute<'src>(tag: &'src Tag, name: &str) -> &'src str {
    tag.attrs
        .iter()
        .find(|attribute| &*attribute.name.local == name)
        .map_or("", |attribute| &attribute.value)
}
