//! The builder: turns a stream of [`Event`]s into a [`Document`].
//!
//! Every format adapter feeds it, so the limits live here once: the depth cap, the link and
//! image allowlists and the whitespace rules. The builder never fails and never recurses: open
//! nodes are a stack, so input nested a million levels deep costs memory, not stack. Its
//! functions are small and free, because the lints of the workspace allow no nesting in a
//! method.

use gatuno_core::LinkTarget;

use crate::domain::link::{image_source, link_target};
use crate::domain::model::{Block, CodeLanguage, Document, ListKind, MAX_DEPTH, Span};

/// The kind of a node, to say which one an [`Event::End`] closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A quotation.
    Quote,
    /// A list.
    List,
    /// One item of a list.
    Item,
    /// A heading.
    Heading,
    /// A paragraph.
    Paragraph,
    /// A block of code.
    CodeBlock,
    /// Emphasis.
    Emphasis,
    /// Strong emphasis.
    Strong,
    /// Inline code.
    CodeSpan,
    /// A link.
    Link,
}

impl Kind {
    const COUNT: usize = 10;

    const fn index(self) -> usize {
        match self {
            Self::Quote => 0,
            Self::List => 1,
            Self::Item => 2,
            Self::Heading => 3,
            Self::Paragraph => 4,
            Self::CodeBlock => 5,
            Self::Emphasis => 6,
            Self::Strong => 7,
            Self::CodeSpan => 8,
            Self::Link => 9,
        }
    }
}

/// What an [`Event::Begin`] opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening<'src> {
    /// A quotation.
    Quote,
    /// A list.
    List(ListKind),
    /// An item of the innermost list.
    Item,
    /// A heading of this level (clamped to 1 to 6).
    Heading(u8),
    /// A paragraph.
    Paragraph,
    /// A block of code, with the name of its language as written.
    CodeBlock(Option<&'src str>),
    /// Emphasis.
    Emphasis,
    /// Strong emphasis.
    Strong,
    /// Inline code.
    CodeSpan,
    /// A link, with its target as written; `None` when it had none.
    Link(Option<&'src str>),
}

/// One step of a parse. Adapters send them in nesting order; the builder tolerates the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event<'src> {
    /// Opens a node.
    Begin(Opening<'src>),
    /// Closes the innermost open node of this kind, and what is open inside it.
    End(Kind),
    /// The language of the innermost open block of code, when it has neither one nor text yet.
    Language(&'src str),
    /// Text, in the whitespace of its source.
    Text(&'src str),
    /// A forced line break.
    LineBreak,
    /// A thematic break.
    Rule,
    /// An image on its own line.
    Image {
        /// The source as written.
        source: &'src str,
        /// The alternative text.
        alt: &'src str,
    },
    /// Ends the paragraph being written without opening anything.
    Boundary,
}

#[derive(Debug)]
struct ListFrame {
    kind: ListKind,
    items: Vec<Vec<Block>>,
    current: Option<Vec<Block>>,
}

#[derive(Debug)]
struct CodeFrame {
    language: Option<CodeLanguage>,
    text: String,
}

#[derive(Debug)]
struct LeafFrame {
    kind: Kind,
    level: u8,
    spans: Vec<Span>,
}

#[derive(Debug)]
struct InlineFrame {
    kind: Kind,
    target: Option<LinkTarget>,
    spans: Vec<Span>,
}

/// One open node.
#[derive(Debug)]
enum Frame {
    /// A node past the depth cap: it is no level, and its content goes to the frame below.
    Flat(Kind),
    Quote(Vec<Block>),
    List(ListFrame),
    Leaf(LeafFrame),
    Code(CodeFrame),
    Inline(InlineFrame),
}

impl Frame {
    const fn kind(&self) -> Kind {
        match self {
            Self::Flat(kind)
            | Self::Leaf(LeafFrame { kind, .. })
            | Self::Inline(InlineFrame { kind, .. }) => *kind,
            Self::Quote(_) => Kind::Quote,
            Self::List(_) => Kind::List,
            Self::Code(_) => Kind::CodeBlock,
        }
    }

    const fn is_flat(&self) -> bool {
        matches!(self, Self::Flat(_))
    }

    /// Text, or a flat node inside text.
    const fn is_text(&self) -> bool {
        match self {
            Self::Leaf(_) | Self::Inline(_) | Self::Code(_) => true,
            Self::Flat(kind) => !matches!(kind, Kind::Quote | Kind::List),
            Self::Quote(_) | Self::List(_) => false,
        }
    }
}

/// Where the last character written fell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Cursor {
    /// After a space, or before anything: the next space is dropped.
    #[default]
    AfterSpace,
    /// After text.
    AfterText,
}

/// Whether whitespace collapses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whitespace {
    Collapse,
    Keep,
}

/// Builds one [`Document`].
#[derive(Debug, Default)]
pub struct Builder {
    frames: Vec<Frame>,
    /// The positions in `frames` of the frames that are levels, so the innermost one is found
    /// without walking past a million flat nodes.
    real: Vec<usize>,
    /// The positions in `frames` of the open frames of each kind, innermost last, so an end
    /// finds what it closes, or that it closes nothing, without a scan.
    open_kinds: [Vec<usize>; Kind::COUNT],
    blocks: Vec<Block>,
    /// Frames that count as a level.
    levels: usize,
    cursor: Cursor,
}

impl Builder {
    /// An empty builder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one event.
    pub fn push(&mut self, event: Event<'_>) {
        match event {
            Event::Begin(opening) => begin(self, opening),
            Event::End(kind) => end(self, kind),
            Event::Language(name) => name_language(self, name),
            Event::Text(text) => add_text(self, text),
            Event::LineBreak => line_break(self),
            Event::Rule => rule(self),
            Event::Image { source, alt } => image(self, source, alt),
            Event::Boundary => close_leaf(self),
        }
    }

    /// Closes what is open and returns the document.
    #[must_use]
    pub fn finish(mut self) -> Document {
        close_all(&mut self);
        Document {
            blocks: self.blocks,
        }
    }
}

fn close_all(builder: &mut Builder) {
    while !builder.frames.is_empty() {
        pop(builder);
    }
}

fn begin(builder: &mut Builder, opening: Opening<'_>) {
    match opening {
        Opening::Quote => begin_container(builder, Frame::Quote(Vec::new()), Kind::Quote),
        Opening::List(kind) => begin_list(builder, kind),
        Opening::Item => begin_item(builder),
        Opening::Heading(level) => begin_leaf(builder, Kind::Heading, level.clamp(1, 6)),
        Opening::Paragraph => begin_leaf(builder, Kind::Paragraph, 0),
        Opening::CodeBlock(language) => begin_code(builder, language),
        Opening::Emphasis => begin_inline(builder, Kind::Emphasis, None),
        Opening::Strong => begin_inline(builder, Kind::Strong, None),
        Opening::CodeSpan => begin_inline(builder, Kind::CodeSpan, None),
        Opening::Link(href) => begin_link(builder, href),
    }
}

/// The most levels open when a node of `kind` opens as a level. A container leaves room for
/// the paragraph inside it, so its limit is one lower.
const fn limit(kind: Kind) -> usize {
    match kind {
        Kind::Quote | Kind::List => MAX_DEPTH.saturating_sub(1),
        _ => MAX_DEPTH,
    }
}

/// Pushes `frame` as a level when the limit of its kind allows, else as a flat node.
fn open(builder: &mut Builder, frame: Frame, kind: Kind) {
    if builder.levels >= limit(kind) {
        push_frame(builder, Frame::Flat(kind));
        return;
    }
    builder.levels = builder.levels.saturating_add(1);
    builder.real.push(builder.frames.len());
    push_frame(builder, frame);
}

fn push_frame(builder: &mut Builder, frame: Frame) {
    let position = builder.frames.len();
    if let Some(open) = builder.open_kinds.get_mut(frame.kind().index()) {
        open.push(position);
    }
    builder.frames.push(frame);
}

fn begin_container(builder: &mut Builder, frame: Frame, kind: Kind) {
    close_leaf(builder);
    open(builder, frame, kind);
}

fn begin_list(builder: &mut Builder, kind: ListKind) {
    let list = ListFrame {
        kind,
        items: Vec::new(),
        current: None,
    };
    begin_container(builder, Frame::List(list), Kind::List);
}

fn begin_item(builder: &mut Builder) {
    close_leaf(builder);
    if let Some(Frame::List(list)) = builder.frames.last_mut() {
        list.items.extend(list.current.take());
        list.current = Some(Vec::new());
    }
}

fn end_item(builder: &mut Builder) {
    close_leaf(builder);
    if let Some(Frame::List(list)) = builder.frames.last_mut() {
        list.items.extend(list.current.take());
    }
}

fn begin_leaf(builder: &mut Builder, kind: Kind, level: u8) {
    close_leaf(builder);
    builder.cursor = Cursor::AfterSpace;
    let leaf = LeafFrame {
        kind,
        level,
        spans: Vec::new(),
    };
    open(builder, Frame::Leaf(leaf), kind);
}

fn begin_code(builder: &mut Builder, language: Option<&str>) {
    close_leaf(builder);
    let code = CodeFrame {
        language: language.and_then(CodeLanguage::new),
        text: String::new(),
    };
    open(builder, Frame::Code(code), Kind::CodeBlock);
}

fn name_language(builder: &mut Builder, name: &str) {
    if let Some(code) = open_code(builder).filter(|code| code.text.trim().is_empty()) {
        code.language = code.language.take().or_else(|| CodeLanguage::new(name));
    }
}

/// The block of code that text goes to, when the innermost level is one.
fn open_code(builder: &mut Builder) -> Option<&mut CodeFrame> {
    match real_top(builder) {
        Some(Frame::Code(code)) => Some(code),
        _ => None,
    }
}

fn begin_inline(builder: &mut Builder, kind: Kind, target: Option<LinkTarget>) {
    ensure_leaf(builder);
    if matches!(real_top(builder), Some(Frame::Code(_))) {
        push_frame(builder, Frame::Flat(kind));
        return;
    }
    let inline = InlineFrame {
        kind,
        target,
        spans: Vec::new(),
    };
    open(builder, Frame::Inline(inline), kind);
}

/// A link with no allowed target keeps its text and loses the link.
fn begin_link(builder: &mut Builder, href: Option<&str>) {
    match href.and_then(link_target) {
        Some(target) => begin_inline(builder, Kind::Link, Some(target)),
        None => begin_flat(builder, Kind::Link),
    }
}

fn begin_flat(builder: &mut Builder, kind: Kind) {
    ensure_leaf(builder);
    push_frame(builder, Frame::Flat(kind));
}

/// The innermost frame that is a level.
fn real_top(builder: &mut Builder) -> Option<&mut Frame> {
    let pos = *builder.real.last()?;
    builder.frames.get_mut(pos)
}

/// The spans that text goes to, when the innermost level takes text.
fn target_spans(builder: &mut Builder) -> Option<&mut Vec<Span>> {
    match real_top(builder) {
        Some(Frame::Leaf(leaf)) => Some(&mut leaf.spans),
        Some(Frame::Inline(inline)) => Some(&mut inline.spans),
        _ => None,
    }
}

/// Makes text and spans land in a paragraph: opens one when the innermost level holds blocks.
fn ensure_leaf(builder: &mut Builder) {
    let takes_text = matches!(
        real_top(builder),
        Some(Frame::Leaf(_) | Frame::Inline(_) | Frame::Code(_))
    );
    if !takes_text {
        begin_implicit(builder);
    }
}

fn begin_implicit(builder: &mut Builder) {
    builder.cursor = Cursor::AfterSpace;
    let leaf = LeafFrame {
        kind: Kind::Paragraph,
        level: 0,
        spans: Vec::new(),
    };
    open(builder, Frame::Leaf(leaf), Kind::Paragraph);
}

/// Ends the paragraph, heading, code block and inline nodes on top of the stack.
fn close_leaf(builder: &mut Builder) {
    while builder.frames.last().is_some_and(Frame::is_text) {
        pop(builder);
    }
}

fn is_open(builder: &Builder, kind: Kind) -> bool {
    innermost(builder, kind).is_some()
}

/// The position of the innermost open frame of `kind`.
fn innermost(builder: &Builder, kind: Kind) -> Option<usize> {
    builder.open_kinds.get(kind.index())?.last().copied()
}

fn end(builder: &mut Builder, kind: Kind) {
    match kind {
        Kind::Item => end_item(builder),
        _ => end_node(builder, kind),
    }
}

fn end_node(builder: &mut Builder, kind: Kind) {
    if let Some(len) = closable(builder, kind) {
        pop_to(builder, len);
    }
}

/// The position of the frame an end of `kind` closes. A paragraph or a span never closes
/// across a container.
fn closable(builder: &Builder, kind: Kind) -> Option<usize> {
    let pos = innermost(builder, kind)?;
    let container = matches!(kind, Kind::Quote | Kind::List);
    (container || innermost_container(builder).is_none_or(|top| pos > top)).then_some(pos)
}

fn innermost_container(builder: &Builder) -> Option<usize> {
    innermost(builder, Kind::Quote).max(innermost(builder, Kind::List))
}

fn pop_to(builder: &mut Builder, len: usize) {
    while builder.frames.len() > len {
        pop(builder);
    }
}

/// Closes the innermost frame into its parent.
fn pop(builder: &mut Builder) {
    let Some(frame) = builder.frames.pop() else {
        return;
    };
    release(builder, &frame);
    fold_frame(builder, frame);
}

fn release(builder: &mut Builder, frame: &Frame) {
    if let Some(open) = builder.open_kinds.get_mut(frame.kind().index()) {
        open.pop();
    }
    if !frame.is_flat() {
        builder.real.pop();
        builder.levels = builder.levels.saturating_sub(1);
    }
}

fn fold_frame(builder: &mut Builder, frame: Frame) {
    match frame {
        Frame::Flat(_) => {}
        Frame::Quote(blocks) => fold_quote(builder, blocks),
        Frame::List(list) => fold_list(builder, list),
        Frame::Leaf(leaf) => fold_leaf(builder, leaf),
        Frame::Code(code) => fold_code(builder, code),
        Frame::Inline(inline) => fold_inline(builder, inline),
    }
}

fn fold_quote(builder: &mut Builder, blocks: Vec<Block>) {
    if !blocks.is_empty() {
        fold_block(builder, Block::Quote { blocks });
    }
}

fn fold_list(builder: &mut Builder, list: ListFrame) {
    let mut items = list.items;
    items.extend(list.current);
    items.retain(|item| !item.is_empty());
    if !items.is_empty() {
        fold_block(
            builder,
            Block::List {
                kind: list.kind,
                items,
            },
        );
    }
}

fn fold_leaf(builder: &mut Builder, mut leaf: LeafFrame) {
    trim_end(&mut leaf.spans);
    if leaf.spans.is_empty() {
        return;
    }
    let spans = leaf.spans;
    let block = match leaf.kind {
        Kind::Heading => Block::Heading {
            level: leaf.level,
            spans,
        },
        _ => Block::Paragraph { spans },
    };
    fold_block(builder, block);
}

fn fold_code(builder: &mut Builder, code: CodeFrame) {
    let CodeFrame { language, text } = code;
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if !text.is_empty() {
        fold_block(
            builder,
            Block::Code {
                language,
                text: text.to_owned(),
            },
        );
    }
}

fn fold_inline(builder: &mut Builder, inline: InlineFrame) {
    let placed = into_span(inline).zip(target_spans(builder));
    if let Some((span, spans)) = placed {
        spans.push(span);
    }
}

fn into_span(inline: InlineFrame) -> Option<Span> {
    let spans = inline.spans;
    if spans.is_empty() {
        return None;
    }
    match (inline.kind, inline.target) {
        (Kind::Emphasis, _) => Some(Span::Emphasis(spans)),
        (Kind::Strong, _) => Some(Span::Strong(spans)),
        (Kind::CodeSpan, _) => Some(Span::Code(plain_text(&spans))),
        (Kind::Link, Some(target)) => Some(Span::Link { target, spans }),
        _ => None,
    }
}

fn fold_block(builder: &mut Builder, block: Block) {
    match real_top(builder) {
        Some(Frame::Quote(blocks)) => blocks.push(block),
        Some(Frame::List(list)) => list.current.get_or_insert_with(Vec::new).push(block),
        Some(_) => {}
        None => builder.blocks.push(block),
    }
}

fn rule(builder: &mut Builder) {
    close_leaf(builder);
    fold_block(builder, Block::Rule);
}

fn image(builder: &mut Builder, source: &str, alt: &str) {
    match image_source(source) {
        Some(found) => place_image(builder, found, alt),
        None => add_text(builder, alt),
    }
}

fn place_image(builder: &mut Builder, source: crate::domain::ImageSource, alt: &str) {
    close_leaf(builder);
    let alt = alt.trim().to_owned();
    fold_block(builder, Block::Image { source, alt });
}

fn line_break(builder: &mut Builder) {
    if let Some(code) = open_code(builder) {
        code.text.push('\n');
        return;
    }
    ensure_leaf(builder);
    if let Some(spans) = target_spans(builder).filter(|spans| !spans.is_empty()) {
        spans.push(Span::LineBreak);
    }
    builder.cursor = Cursor::AfterSpace;
}

fn add_text(builder: &mut Builder, text: &str) {
    let blank = text.chars().all(char::is_whitespace);
    let between_blocks = matches!(
        real_top(builder),
        None | Some(Frame::Quote(_) | Frame::List(_))
    );
    if blank && between_blocks {
        return;
    }
    ensure_leaf(builder);
    write_text(builder, &text.replace('\0', ""));
}

fn write_text(builder: &mut Builder, text: &str) {
    if let Some(code) = open_code(builder) {
        code.text.push_str(text);
        return;
    }
    let mode = if is_open(builder, Kind::CodeSpan) {
        Whitespace::Keep
    } else {
        Whitespace::Collapse
    };
    let (written, cursor) = collapse(text, builder.cursor, mode);
    builder.cursor = cursor;
    if let Some(spans) = target_spans(builder) {
        append_text(spans, written);
    }
}

/// `text` with each run of whitespace made one space, and none at the start of a paragraph.
fn collapse(text: &str, start: Cursor, mode: Whitespace) -> (String, Cursor) {
    if mode == Whitespace::Keep {
        return (text.to_owned(), Cursor::AfterText);
    }
    let folded = (String::new(), start);
    text.chars()
        .fold(folded, |(out, cursor), chr| step(out, cursor, chr))
}

fn step(mut out: String, cursor: Cursor, chr: char) -> (String, Cursor) {
    if !chr.is_whitespace() {
        out.push(chr);
        return (out, Cursor::AfterText);
    }
    if cursor == Cursor::AfterText {
        out.push(' ');
    }
    (out, Cursor::AfterSpace)
}

fn append_text(spans: &mut Vec<Span>, text: String) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(Span::Text(last)) => last.push_str(&text),
        _ => spans.push(Span::Text(text)),
    }
}

fn trim_end(spans: &mut Vec<Span>) {
    while trim_once(spans) {}
}

/// Drops one empty or trailing-blank span at the end; true when it removed a span.
fn trim_once(spans: &mut Vec<Span>) -> bool {
    let removable = match spans.last_mut() {
        Some(Span::LineBreak) => true,
        Some(Span::Text(text)) => trim_text(text),
        _ => false,
    };
    removable && spans.pop().is_some()
}

fn trim_text(text: &mut String) -> bool {
    let kept = text.trim_end().len();
    text.truncate(kept);
    text.is_empty()
}

/// The text of `spans` without their structure.
fn plain_text(spans: &[Span]) -> String {
    spans.iter().map(span_text).collect()
}

fn span_text(span: &Span) -> String {
    match span {
        Span::Text(text) | Span::Code(text) => text.clone(),
        Span::LineBreak => "\n".to_owned(),
        Span::Emphasis(inner) | Span::Strong(inner) | Span::Link { spans: inner, .. } => {
            plain_text(inner)
        }
    }
}
