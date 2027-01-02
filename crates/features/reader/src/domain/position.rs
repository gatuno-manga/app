//! The position of a text chapter (#942, `READ-C30`), in the pages the website counts, so the
//! app and the website mean the same place by a page.
//!
//! Two counts of words take part, and they never need to agree:
//!
//! - the number of pages comes from the raw text, counted as the website counts it
//!   ([`count_words`]);
//! - where the reader is comes from the blocks of the [`Document`], which is what the screen
//!   draws. Only the ratio of these words is used, so what the renderer drops (a script, the URL
//!   of a link) or adds nothing of (an image) moves no page count.

use crate::domain::{Block, Document, Span};

/// The words of one page, as on the website.
pub const WORDS_PER_PAGE: u32 = 300;

/// The thousandths of a whole block.
const WHOLE: u16 = 1000;

/// A place in the text: a block of the document and how much of it is before the place, in
/// thousandths. For the top of the screen it is what is above it; for the bottom, what is above
/// the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Place {
    /// The index of the block in the document.
    pub block: u32,
    /// From 0, the start of the block, to 1000, its end.
    pub thousandths: u16,
}

impl Place {
    /// The start of the text.
    pub const TOP: Self = Self {
        block: 0,
        thousandths: 0,
    };

    const fn end_of(block: u32) -> Self {
        Self {
            block,
            thousandths: WHOLE,
        }
    }
}

/// How much of a text chapter was read at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TextReach {
    /// Under 80% of the read part.
    #[default]
    Partly,
    /// 80% of the read part or more: the chapter counts as read (`READ-C25`).
    Most,
    /// The end of the text is on the screen: the chapter is completed.
    End,
}

/// Whether the whole text is on the screen at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The top and the end are on the screen.
    Whole,
    /// A part of it is not.
    Part,
}

/// What one report of the screen stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// The page, from 0.
    pub page: u32,
    /// How much was read.
    pub reach: TextReach,
    /// Whether nothing is off the screen.
    pub fit: Fit,
}

/// The words of the raw text of a chapter, counted exactly as the website counts them.
///
/// As in its `reading-time.ts`, every `<...>` is a space, the characters `#`, `*`, `_`, `~` and the
/// backtick are removed, and the rest is split at what JavaScript calls white space.
#[must_use]
pub fn count_words(content: &str) -> u32 {
    let mut words = Words::default();
    let mut rest = content;
    while let Some((before, after)) = next_tag(rest) {
        words.read(before);
        words.end();
        rest = after;
    }
    words.read(rest);
    words.count
}

/// What is before the first tag of `text` and after it. A `<` with no `>` after it is no tag,
/// and then no later one is either.
fn next_tag(text: &str) -> Option<(&str, &str)> {
    let (before, tag) = text.split_once('<')?;
    let (_, after) = tag.split_once('>')?;
    Some((before, after))
}

/// What the count read last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Read {
    #[default]
    Space,
    Word,
}

#[derive(Debug, Default)]
struct Words {
    count: u32,
    read: Read,
}

impl Words {
    fn read(&mut self, text: &str) {
        text.chars()
            .filter(|each| !matches!(each, '#' | '*' | '_' | '~' | '`'))
            .for_each(|each| self.push(each));
    }

    fn push(&mut self, character: char) {
        let read = read_of(character);
        let starts = read == Read::Word && self.read == Read::Space;
        self.count = self.count.saturating_add(u32::from(starts));
        self.read = read;
    }

    const fn end(&mut self) {
        self.read = Read::Space;
    }
}

const fn read_of(character: char) -> Read {
    if is_space(character) {
        Read::Space
    } else {
        Read::Word
    }
}

/// The white space of JavaScript's `\s`, which is not that of [`char::is_whitespace`]: it has
/// U+FEFF and lacks U+0085.
const fn is_space(character: char) -> bool {
    matches!(
        character,
        '\t'..='\r'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// Whether the bottom of the screen is the end of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bottom {
    End,
    Before,
}

/// The words, in thousandths, that a screen leaves above it and off it.
#[derive(Debug, Clone, Copy)]
struct Measured {
    above: u64,
    outside: u64,
    bottom: Bottom,
}

/// The pages of one text chapter and where its words are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPosition {
    pages: u32,
    /// The words before each block of the document, and then all of them.
    before: Vec<u64>,
}

impl TextPosition {
    /// The position over the raw text `content` and the `document` parsed from it; a text with
    /// no document has its pages and no place.
    #[must_use]
    pub fn of(content: &str, document: Option<&Document>) -> Self {
        let blocks = document.map_or(&[][..], |each| &each.blocks);
        let before = words_before(blocks);
        Self {
            pages: count_words(content).div_ceil(WORDS_PER_PAGE).max(1),
            before,
        }
    }

    /// The number of pages: one at least, also for an empty text.
    #[must_use]
    pub const fn pages(&self) -> u32 {
        self.pages
    }

    /// What the screen stands for when `first` is the place at its top and `last` the one at
    /// its bottom. `None` for a place past the end and for a bottom above the top.
    ///
    /// The read part is the words above the top over the words that are not on the screen, as
    /// the website's is the scroll over the longest scroll. When every word is on the screen it
    /// is all of it at the end of the text, and none before.
    #[must_use]
    pub fn seen(&self, first: Place, last: Place) -> Option<Seen> {
        let above = self.units(first)?;
        let shown = self.units(last)?;
        let below = self.total().saturating_sub(shown);
        let measured = Measured {
            above,
            outside: above.saturating_add(below),
            bottom: self.bottom_at(last),
        };
        (first <= last).then(|| Seen {
            page: self.page_of(measured),
            reach: reach_of(measured),
            fit: fit_of(first, measured.bottom),
        })
    }

    /// The place `page` stands for: `(page + 0.1) / pages` of the words, as the website goes
    /// back to. Page 0 is the top. A page past the end is the last.
    #[must_use]
    pub fn place_of(&self, page: u32) -> Place {
        let page = u64::from(page.min(self.pages.saturating_sub(1)));
        // A tenth into the page, but the top for the first one.
        let tenths = page.saturating_mul(10).saturating_add(u64::from(page > 0));
        let whole = u64::from(self.pages).saturating_mul(10).max(1);
        let target = tenths.saturating_mul(self.total()).div_ceil(whole);
        self.at(target)
    }

    /// The place of `target` thousandths of a word from the start, rounded up.
    fn at(&self, target: u64) -> Place {
        let ends = self.before.iter().skip(1);
        let mut blocks = (0u32..).zip(self.before.iter().zip(ends));
        let thousand = u64::from(WHOLE);
        let found = blocks.find(|(_, (_, end))| end.saturating_mul(thousand) > target);
        let found = found.filter(|_| target > 0);
        found.map_or(Place::TOP, |each| within(each, target))
    }

    /// The words before `place`, in thousandths of a word.
    fn units(&self, place: Place) -> Option<u64> {
        let block = usize::try_from(place.block).ok()?;
        let start = *self.before.get(block)?;
        let end = *self.before.get(block.checked_add(1)?)?;
        let part = u64::from(place.thousandths);
        let words = end.saturating_sub(start);
        let units = start.saturating_mul(u64::from(WHOLE));
        (place.thousandths <= WHOLE).then_some(units.saturating_add(words.saturating_mul(part)))
    }

    fn total(&self) -> u64 {
        let words = self.before.last().copied().unwrap_or(0);
        words.saturating_mul(u64::from(WHOLE))
    }

    /// Whether `place` is the end of the last block.
    fn bottom_at(&self, place: Place) -> Bottom {
        let last = self.before.len().checked_sub(2);
        let last = last.and_then(|each| u32::try_from(each).ok());
        match last {
            Some(block) if place == Place::end_of(block) => Bottom::End,
            _ => Bottom::Before,
        }
    }

    /// `floor(read part x pages)`, at most the last page.
    fn page_of(&self, measured: Measured) -> u32 {
        let pages = u64::from(self.pages);
        let reached = measured.above.saturating_mul(pages);
        let reached = reached.checked_div(measured.outside).unwrap_or(0);
        let page = match measured.bottom {
            Bottom::End => pages,
            Bottom::Before => reached,
        };
        let last = self.pages.saturating_sub(1);
        u32::try_from(page).unwrap_or(last).min(last)
    }
}

/// The place of `target` in the block of the words from `start` to `end`.
fn within((block, (&start, &end)): (u32, (&u64, &u64)), target: u64) -> Place {
    let into = target.saturating_sub(start.saturating_mul(u64::from(WHOLE)));
    let part = into.div_ceil(end.saturating_sub(start).max(1));
    Place {
        block,
        thousandths: u16::try_from(part).unwrap_or(WHOLE).min(WHOLE),
    }
}

fn fit_of(first: Place, bottom: Bottom) -> Fit {
    match (first == Place::TOP, bottom) {
        (true, Bottom::End) => Fit::Whole,
        _ => Fit::Part,
    }
}

const fn reach_of(measured: Measured) -> TextReach {
    let Measured { above, outside, .. } = measured;
    match measured.bottom {
        Bottom::End => TextReach::End,
        Bottom::Before if outside > 0 && most(above, outside) => TextReach::Most,
        Bottom::Before => TextReach::Partly,
    }
}

/// 80% of the read part or more, in integers.
const fn most(above: u64, outside: u64) -> bool {
    above.saturating_mul(5) >= outside.saturating_mul(4)
}

/// The words before each block, and then all of them.
fn words_before(blocks: &[Block]) -> Vec<u64> {
    let mut before = vec![0];
    let mut total = 0u64;
    for block in blocks {
        total = total.saturating_add(words_of(block));
        before.push(total);
    }
    before
}

/// The words a block draws. An image draws none.
fn words_of(block: &Block) -> u64 {
    let mut text = String::new();
    block_text(&mut text, block);
    let words = text.split(is_space).filter(|word| !word.is_empty());
    u64::try_from(words.count()).unwrap_or(u64::MAX)
}

fn block_text(text: &mut String, block: &Block) {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph { spans } => spans_text(text, spans),
        Block::List { items, .. } => items.iter().for_each(|item| blocks_text(text, item)),
        Block::Quote { blocks } => blocks_text(text, blocks),
        Block::Code { text: code, .. } => text.push_str(code),
        Block::Rule | Block::Image { .. } => {}
    }
    text.push(' ');
}

fn blocks_text(text: &mut String, blocks: &[Block]) {
    for block in blocks {
        block_text(text, block);
    }
}

fn spans_text(text: &mut String, spans: &[Span]) {
    for span in spans {
        span_text(text, span);
    }
}

fn span_text(text: &mut String, span: &Span) {
    match span {
        Span::Text(part) | Span::Code(part) => text.push_str(part),
        Span::Emphasis(spans) | Span::Strong(spans) | Span::Link { spans, .. } => {
            spans_text(text, spans);
        }
        Span::LineBreak => text.push(' '),
    }
}
