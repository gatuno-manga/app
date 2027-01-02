//! `UniFFI` bindings of the `gatuno-reader` crate.
//!
//! The document model of a text chapter (#477) crosses as plain records and enums, and nothing
//! else of it does: no HTML, no Markdown and no message. A link target and an image reference
//! are newtypes (value classes in Kotlin, ADR 0002): a reference Rust resolves to a file and a
//! URL Kotlin hands to a view intent, never one Compose fetches. A heading level is an unsigned integer, a list kind an
//! enum, and no record has a Boolean field.
//!
//! The reader screen (#473): [`Reader::open`] builds a [`ReaderScreen`] from the chapter id and
//! the page of the reader destination. It has a state stream, commands, and a page request by
//! position that answers with the file of the page for the image pipeline (the path request of
//! `images`, keyed by chapter and position). The state, the pages and the failures are typed:
//! no message string, no Boolean field, no image bytes.

use std::sync::Arc;

use gatuno_core::{ChapterId, ErrorCode};
use gatuno_reader::adapters::FormatParser;
use gatuno_reader::application::{Finished, ParseText, Screen};
use gatuno_reader::domain::{self as model, ImageSource, LinkTarget};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `reader` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Reader {
    inner: gatuno_reader::Reader,
    gate: Gate,
}

impl Feature for Reader {
    /// Over `content`, the downloaded copies, the page cache, `progress`, the client, the
    /// documents directory and the runtime its screens load on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let content = over.domains.content.inner();
        let downloads = over.domains.downloads.inner();
        let reading = gatuno_downloads::Reading::build(downloads, Arc::clone(&content));
        let wiring = gatuno_reader::Wiring {
            content,
            reading: Arc::new(reading),
            images: over.capabilities.images.inner(),
            progress: over.domains.progress.inner(),
            http: over.capabilities.http.inner(),
            documents: over.documents_dir.to_path_buf(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_reader::Reader::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Reader {
    /// The screen of a reader destination: the chapter and the page it was opened at (`None`
    /// is the page kept in progress for the chapter, else 0, and 0 for a finished chapter). A
    /// guest can open it. It loads on its own and returns at once with the loading state; the caller closes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(
        &self,
        chapter_id: ChapterId,
        page: Option<u32>,
    ) -> Result<Arc<ReaderScreen>, ErrorCode> {
        self.gate.enter()?;
        let screen = self.inner.open(chapter_id, page);
        Ok(Arc::new(ReaderScreen {
            screen: Arc::new(screen),
            gate: self.gate.clone(),
        }))
    }

    /// Parses the bytes of a text chapter into its document. A pure function of its input:
    /// it reads no store and makes no request. Invalid UTF-8 is replaced, and malformed markup
    /// gives a document.
    ///
    /// # Errors
    ///
    /// [`TextParseError::TooLarge`] for an input over 2 MiB, before any parsing, or the code of
    /// a refusing gate.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI hands a byte array over as an owned vector"
    )]
    pub fn parse_text(
        &self,
        format: TextFormat,
        input: Vec<u8>,
    ) -> Result<TextDocument, TextParseError> {
        self.gate.enter().map_err(TextParseError::from)?;
        let document = ParseText::new(FormatParser).run(format.into(), &input)?;
        Ok(TextDocument::from(&document))
    }
}

/// The format a text chapter is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextFormat {
    /// HTML.
    Html,
    /// Markdown.
    Markdown,
    /// Plain text.
    Plain,
}

impl From<TextFormat> for model::TextFormat {
    fn from(format: TextFormat) -> Self {
        match format {
            TextFormat::Html => Self::Html,
            TextFormat::Markdown => Self::Markdown,
            TextFormat::Plain => Self::Plain,
        }
    }
}

impl From<model::TextFormat> for TextFormat {
    fn from(format: model::TextFormat) -> Self {
        match format {
            model::TextFormat::Html => Self::Html,
            model::TextFormat::Markdown => Self::Markdown,
            model::TextFormat::Plain => Self::Plain,
        }
    }
}

/// Why a text chapter gave no document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum TextParseError {
    /// The input is larger than 2 MiB.
    #[error("text chapter larger than the limit")]
    TooLarge,
    /// A shared code: the gate refused the command.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for TextParseError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<model::ParseError> for TextParseError {
    fn from(error: model::ParseError) -> Self {
        match error {
            model::ParseError::TooLarge => Self::TooLarge,
        }
    }
}

/// A parsed chapter: blocks in reading order, at most 16 levels deep.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextDocument {
    /// The blocks, top to bottom.
    pub blocks: Vec<TextBlock>,
}

/// The kind of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextListKind {
    /// Items with a bullet.
    Bulleted,
    /// Items numbered one by one.
    Numbered {
        /// The number of the first item: 1 unless the chapter says another, within 999,999,999
        /// of zero and possibly negative.
        start: i32,
    },
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextListItem {
    /// The blocks of the item.
    pub blocks: Vec<TextBlock>,
}

/// A block of the chapter.
#[expect(
    clippy::use_self,
    reason = "the UniFFI derive does not accept `Self` in a field type"
)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum TextBlock {
    /// A heading.
    Heading {
        /// 1 to 6; 1 is the largest.
        level: u8,
        /// Its text.
        spans: Vec<TextSpan>,
    },
    /// A paragraph.
    Paragraph {
        /// Its text.
        spans: Vec<TextSpan>,
    },
    /// A list.
    ListBlock {
        /// Bulleted or numbered.
        kind: TextListKind,
        /// The items, in order.
        items: Vec<TextListItem>,
    },
    /// A quotation.
    Quote {
        /// What is quoted.
        blocks: Vec<TextBlock>,
    },
    /// A block of code, whitespace kept.
    Code {
        /// The language the chapter names, such as `rust`, in lower case: at most 32 ASCII
        /// letters, digits and `+ - . _ #`. A name to look up, not one of a known list.
        language: Option<String>,
        /// The code.
        text: String,
    },
    /// A thematic break.
    Rule,
    /// An image on its own line.
    Image {
        /// A reference Rust resolves to a file; the renderer never fetches it.
        reference: ImageSource,
        /// The alternative text, empty when there is none.
        alt: String,
    },
}

/// A run of text inside a block.
#[expect(
    clippy::use_self,
    reason = "the UniFFI derive does not accept `Self` in a field type"
)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum TextSpan {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// Emphasis.
    Emphasis {
        /// What is emphasised.
        spans: Vec<TextSpan>,
    },
    /// Strong emphasis.
    Strong {
        /// What is emphasised.
        spans: Vec<TextSpan>,
    },
    /// Inline code.
    Code {
        /// The code.
        text: String,
    },
    /// A link; only `http` and `https` targets are kept.
    Link {
        /// The target URL, `http` or `https`.
        target: LinkTarget,
        /// The text of the link.
        spans: Vec<TextSpan>,
    },
    /// A forced line break.
    LineBreak,
}

impl From<&model::Document> for TextDocument {
    fn from(document: &model::Document) -> Self {
        Self {
            blocks: blocks(&document.blocks),
        }
    }
}

fn blocks(list: &[model::Block]) -> Vec<TextBlock> {
    list.iter().map(block).collect()
}

fn block(source: &model::Block) -> TextBlock {
    match source {
        model::Block::Heading { level, spans: list } => TextBlock::Heading {
            level: *level,
            spans: spans(list),
        },
        model::Block::Paragraph { spans: list } => TextBlock::Paragraph { spans: spans(list) },
        model::Block::List { kind, items } => list(*kind, items),
        model::Block::Quote { blocks: inner } => TextBlock::Quote {
            blocks: blocks(inner),
        },
        model::Block::Code { language, text } => TextBlock::Code {
            language: language.as_ref().map(|name| name.as_str().to_owned()),
            text: text.clone(),
        },
        model::Block::Rule => TextBlock::Rule,
        model::Block::Image { source, alt } => TextBlock::Image {
            reference: source.clone(),
            alt: alt.clone(),
        },
    }
}

fn list(kind: model::ListKind, items: &[Vec<model::Block>]) -> TextBlock {
    let kind = match kind {
        model::ListKind::Bulleted => TextListKind::Bulleted,
        model::ListKind::Numbered(start) => TextListKind::Numbered { start: start.get() },
    };
    let items = items
        .iter()
        .map(|item| TextListItem {
            blocks: blocks(item),
        })
        .collect();
    TextBlock::ListBlock { kind, items }
}

fn spans(list: &[model::Span]) -> Vec<TextSpan> {
    list.iter().map(span).collect()
}

fn span(source: &model::Span) -> TextSpan {
    match source {
        model::Span::Text(text) => TextSpan::Text { text: text.clone() },
        model::Span::Emphasis(inner) => TextSpan::Emphasis {
            spans: spans(inner),
        },
        model::Span::Strong(inner) => TextSpan::Strong {
            spans: spans(inner),
        },
        model::Span::Code(text) => TextSpan::Code { text: text.clone() },
        model::Span::Link {
            target,
            spans: inner,
        } => TextSpan::Link {
            target: target.clone(),
            spans: spans(inner),
        },
        model::Span::LineBreak => TextSpan::LineBreak,
    }
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod screen_tests;

#[cfg(test)]
mod tests {
    use super::{Reader, TextBlock, TextFormat, TextListKind, TextParseError, TextSpan};
    use crate::gate::Gate;

    const LIMIT: usize = 2_097_152;

    fn reader() -> Reader {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        let directory = tempfile::TempDir::new().expect("directory");
        let gate = Gate::new(runtime.handle().clone());
        // The parser reads no store and no file: the runtime and the directory may go.
        super::screen_tests::wired(&runtime, &directory, gate)
    }

    fn quoted_spans(input: &str) -> Vec<TextSpan> {
        let document = reader()
            .parse_text(TextFormat::Markdown, input.as_bytes().to_vec())
            .expect("parses");
        let quoted = match document.blocks.into_iter().next() {
            Some(TextBlock::Quote { blocks }) => blocks,
            _ => Vec::new(),
        };
        match quoted.into_iter().next() {
            Some(TextBlock::Paragraph { spans }) => spans,
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_link_crosses_with_its_target_and_a_denied_one_does_not() {
        let spans = quoted_spans("> a [l](https://h/p) [x](javascript:1)");
        let links: Vec<&TextSpan> = spans
            .iter()
            .filter(|span| matches!(span, TextSpan::Link { .. }))
            .collect();
        assert_eq!(links.len(), 1);
        assert!(matches!(
            links.first(),
            Some(TextSpan::Link { target, .. }) if target.as_str() == "https://h/p"
        ));
    }

    #[test]
    fn blocks_cross_as_records_and_enums() {
        let input = b"# T\n\n![i](p.png)".to_vec();
        let document = reader()
            .parse_text(TextFormat::Markdown, input)
            .expect("parses");
        assert!(matches!(
            document.blocks.first(),
            Some(TextBlock::Heading { level: 1, .. })
        ));
        assert!(matches!(
            document.blocks.get(1),
            Some(TextBlock::Image { reference, .. }) if reference.as_str() == "p.png"
        ));
    }

    #[test]
    fn a_list_start_and_a_code_language_cross() {
        let input = b"<ol start=-3><li>a</ol><pre><code class=language-C++>x</code></pre>".to_vec();
        let document = reader()
            .parse_text(TextFormat::Html, input)
            .expect("parses");
        assert!(matches!(
            document.blocks.first(),
            Some(TextBlock::ListBlock {
                kind: TextListKind::Numbered { start: -3 },
                ..
            })
        ));
        let language = Some("c++".to_owned());
        let text = "x".to_owned();
        assert_eq!(
            document.blocks.get(1),
            Some(&TextBlock::Code { language, text })
        );
    }

    #[test]
    fn an_input_over_the_limit_is_too_large() {
        let over = reader().parse_text(TextFormat::Plain, vec![b'a'; LIMIT + 1]);
        assert_eq!(over, Err(TextParseError::TooLarge));
        let at_limit = reader().parse_text(TextFormat::Plain, vec![b'a'; LIMIT]);
        assert!(at_limit.is_ok());
    }
}

/// The screen object of the reader. Kotlin gets it from [`Reader::open`] and closes it when
/// the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct ReaderScreen {
    screen: Arc<Screen>,
    gate: Gate,
}

#[uniffi::export]
impl ReaderScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<ReaderState, ErrorCode> {
        self.gate.enter()?;
        Ok(ReaderState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn ReaderStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// The file of page `position` of the open chapter, from the download or the page cache.
    /// It is the path the image atom hands to its decoder and never one Kotlin opens for any
    /// other use. Cancelling the call stops a download no other call waits for.
    ///
    /// # Errors
    ///
    /// [`ReaderPageError`].
    pub async fn page_file(&self, position: u32) -> Result<String, ReaderPageError> {
        let command = file_of(Arc::clone(&self.screen), position);
        self.gate.run_cancellable(command).await
    }

    /// Waits until page `position`, whose [`ReaderScreen::page_file`] just failed, may be asked
    /// for again: `true` when the server answers again, or the network of the device changed,
    /// after a request that got no answer. `false`, at once, for a page that was refused, and
    /// when the chapter changes or the core refuses commands. Cancelling the call ends the wait.
    pub async fn may_ask_page_again(&self, position: u32) -> bool {
        let waiting = again(Arc::clone(&self.screen), position);
        self.gate.run_cancellable(waiting).await.unwrap_or(false)
    }

    /// The file of the image that the text of the open chapter shows from `reference`, one of
    /// the image blocks of its document. Rust resolves the reference and fetches it: Kotlin never
    /// parses it. The answer is the path the image atom hands to its decoder and never one Kotlin
    /// opens for any other use. Cancelling the call stops a download no other call waits for.
    ///
    /// # Errors
    ///
    /// [`ReaderPageError`]; `OutOfRange` when the open chapter shows no such image.
    pub async fn image_file(&self, reference: ImageSource) -> Result<String, ReaderPageError> {
        let command = image_of(Arc::clone(&self.screen), reference);
        self.gate.run_cancellable(command).await
    }

    /// The file of an image of the text was gone when the decoder opened it: the next request
    /// for the image downloads it again, once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn report_image_missing(&self, reference: ImageSource) -> Result<(), ErrorCode> {
        let screen = Arc::clone(&self.screen);
        let report = move || screen.report_image_missing(&reference);
        self.gate.run(off_the_workers(report)).await
    }

    /// The file of an image of the text was there but did not decode: the next request for the
    /// image downloads it again, once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn report_image_undecodable(&self, reference: ImageSource) -> Result<(), ErrorCode> {
        let screen = Arc::clone(&self.screen);
        let report = move || screen.report_image_undecodable(&reference);
        self.gate.run(off_the_workers(report)).await
    }

    /// The file of the document of the open chapter (PDF or EPUB), from the download or the
    /// document cache. It is the path the document renderer opens and never one Kotlin opens
    /// for any other use. Cancelling the call stops a download no other call waits for.
    ///
    /// # Errors
    ///
    /// [`ReaderDocumentError`].
    pub async fn document_file(&self) -> Result<String, ReaderDocumentError> {
        let command = document_of(Arc::clone(&self.screen));
        self.gate.run_cancellable(command).await
    }

    /// The file of the document was gone when the renderer opened it: the next request for the
    /// document downloads it again, once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn report_document_missing(&self) -> Result<(), ErrorCode> {
        let command = reported_document_missing(Arc::clone(&self.screen));
        self.gate.run(command).await
    }

    /// The file of a page was gone when the decoder opened it: the next request for the page
    /// downloads it again, once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn report_page_missing(&self, position: u32) -> Result<(), ErrorCode> {
        let command = reported_missing(Arc::clone(&self.screen), position);
        self.gate.run(command).await
    }

    /// The file of a page was there but did not decode: the next request for the page
    /// downloads it again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn report_page_undecodable(&self, position: u32) -> Result<(), ErrorCode> {
        let command = reported_undecodable(Arc::clone(&self.screen), position);
        self.gate.run(command).await
    }

    /// Loads the chapter again, after a "not ready", a failure or the offline state. In the
    /// offline state the first request of the load is the probe of the server: when it still
    /// does not answer, the state stays offline with `still_offline` one higher, once per
    /// failed try, so the screen can announce it. The chapter also loads on its own when the
    /// server answers again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// The "page visible" command: `page` is on screen. It is reported to progress (a guest's
    /// stays on the device) and returns at once; nothing waits for the store. Going back is
    /// saved like going forward. The page the chapter opened at, and a page on the way to it, is
    /// not saved; a page past the end of an image chapter is ignored.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn page_visible(&self, page: u32) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.page_visible(page);
        Ok(())
    }

    /// The "text visible" command (`READ-C30`): the screen of a text chapter shows the text from
    /// `first`, at its top, to `last`, at its bottom. The place of each is the block and how much
    /// of it is before that edge of the screen: 0 thousandths at the start of a block, 1000 at
    /// its end, so the end of the text is 1000 of the last block. Send it once when the text is
    /// laid out at the place the state gives, and then as the user scrolls: the first one is
    /// where the chapter was put and is not a move, and neither is one with the same `first` as
    /// the one before, as after a rotation (a text that then fits whole on the screen is read all
    /// the same). It returns at once. A place past the end is ignored.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn text_visible(&self, first: ReaderPlace, last: ReaderPlace) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.text_visible(first.into(), last.into());
        Ok(())
    }

    /// The "chapter finished" command, for "Next chapter": stores the last page, completed and
    /// the read mark of the open chapter, and answers when they are stored. Call it before the
    /// command that leaves the chapter. It does nothing while no chapter is open, for a document
    /// chapter, and when the user changed and the new one has read this chapter already. Not
    /// [`ReaderScreen::finish`], which closes the object.
    ///
    /// # Errors
    ///
    /// [`ErrorCode::Transient`] when the store failed: calling it again tries again. The code of
    /// the gate, when the core refuses every command.
    pub async fn mark_finished(&self) -> Result<(), ErrorCode> {
        let command = marked_finished(Arc::clone(&self.screen));
        self.gate.run(command).await
    }

    /// The user scrolled or zoomed the open chapter: no position of another device moves it from
    /// now on (`READ-C31`). A page that becomes visible says so by itself, so this is for a
    /// scroll that stays on its page. It returns at once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn scrolled(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.scrolled();
        Ok(())
    }

    /// The reader goes to another chapter and keeps this object for the way back: nothing moves
    /// it from now on, and the progress that waits is sent at once (`SYNC-C13`). It returns at
    /// once.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn leave(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.leave();
        Ok(())
    }

    /// The page the reader is on: the page it opened at (the one kept in progress when the
    /// destination gave none) until a page becomes visible. The screen keeps it with its saved
    /// inputs and builds the new object from it after the process was recreated.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn current_page(&self) -> Result<u32, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.current_page())
    }

    /// Ends the session and cancels its requests; every later command does nothing. Not named
    /// `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

async fn again(screen: Arc<Screen>, position: u32) -> Result<bool, ErrorCode> {
    Ok(screen.may_ask_again(position).await)
}

async fn file_of(screen: Arc<Screen>, position: u32) -> Result<String, ReaderPageError> {
    let file = screen.page(position).await?;
    Ok(file.to_string_lossy().into_owned())
}

/// Runs a report off the async workers: it deletes a row and a file.
async fn off_the_workers(report: impl FnOnce() + Send + 'static) -> Result<(), ErrorCode> {
    let done = tokio::task::spawn_blocking(report).await;
    done.map_err(|_| ErrorCode::Transient)
}

async fn image_of(screen: Arc<Screen>, reference: ImageSource) -> Result<String, ReaderPageError> {
    let file = screen.image(&reference).await?;
    Ok(file.to_string_lossy().into_owned())
}

async fn document_of(screen: Arc<Screen>) -> Result<String, ReaderDocumentError> {
    let file = screen.document().await?;
    Ok(file.to_string_lossy().into_owned())
}

async fn reported_document_missing(screen: Arc<Screen>) -> Result<(), ErrorCode> {
    screen.report_document_missing().await;
    Ok(())
}

async fn reported_undecodable(screen: Arc<Screen>, position: u32) -> Result<(), ErrorCode> {
    screen.report_page_undecodable(position).await;
    Ok(())
}

async fn reported_missing(screen: Arc<Screen>, position: u32) -> Result<(), ErrorCode> {
    screen.report_page_missing(position).await;
    Ok(())
}

async fn marked_finished(screen: Arc<Screen>) -> Result<(), ErrorCode> {
    match screen.mark_finished().await {
        Finished::Stored | Finished::Nothing => Ok(()),
        Finished::Failed => Err(ErrorCode::Transient),
    }
}

/// How a chapter is delivered, which picks the reader the screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderContentType {
    /// Page images.
    Image,
    /// Text.
    Text,
    /// A document file: PDF or EPUB.
    Document,
}

/// Where the pages of the open chapter come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderSource {
    /// The downloaded copy on this device.
    Downloaded,
    /// The server, through the page cache.
    Online,
}

/// What is known of a page before its image is asked for.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderPage {
    /// The position in the chapter, from 0.
    pub position: u32,
    /// The width in pixels, when the api gave it.
    pub width: Option<u32>,
    /// The height in pixels, when the api gave it.
    pub height: Option<u32>,
    /// The `BlurHash` placeholder, when the api gave one.
    pub blur_hash: Option<String>,
}

/// An opened chapter.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderChapter {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// The book it belongs to.
    pub book_id: gatuno_core::BookId,
    /// The title, when the server has one.
    pub title: Option<String>,
    /// The title of the book, when this device has it saved.
    pub book_title: Option<String>,
    /// The position of the chapter in the book, such as `10` or `10.5`, to name a chapter with no
    /// title by.
    pub number: String,
    /// Which reader to show.
    pub content_type: ReaderContentType,
    /// Where its pages come from now: it changes when a broken download moves the chapter
    /// online.
    pub source: ReaderSource,
    /// The pages of an image chapter, and of a text chapter that is drawn: 300 words each, as
    /// the website counts them, with a position and no image. None for a document.
    pub pages: Vec<ReaderPage>,
    /// The page to show first.
    pub start_page: u32,
    /// The previous chapter.
    pub previous: ReaderNeighbour,
    /// The next chapter.
    pub next: ReaderNeighbour,
    /// What the chapter holds besides pages: the parsed text, or the format of the document.
    pub body: ReaderBody,
    /// The groups the chapter is credited to, in order; none when the server names none.
    pub scan_groups: Vec<ReaderScanGroup>,
    /// What this device has saved of the next chapter; none without a row of it. Live with
    /// `next`.
    pub next_name: Option<ReaderChapterName>,
}

/// The names of another chapter of the book.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderChapterName {
    /// The chapter they are of.
    pub chapter_id: ChapterId,
    /// Its title, when the server has one.
    pub title: Option<String>,
    /// Its position in the book, such as `10` or `10.5`.
    pub number: String,
}

impl From<&model::ChapterName> for ReaderChapterName {
    fn from(name: &model::ChapterName) -> Self {
        Self {
            chapter_id: name.chapter_id.clone(),
            title: name.title.clone(),
            number: name.number.clone(),
        }
    }
}

/// A group a chapter is credited to.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderScanGroup {
    /// Its name as the server has it: never empty, at most 100 characters.
    pub name: String,
    /// Its page, `http` or `https`, when it has one.
    pub link: Option<LinkTarget>,
}

impl From<&model::ScanGroup> for ReaderScanGroup {
    fn from(group: &model::ScanGroup) -> Self {
        Self {
            name: group.name.clone(),
            link: group.link.clone(),
        }
    }
}

/// The chapter next to the open one, and whether it can be opened now. Live: it changes with
/// the server answering or not and with the downloads.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderNeighbour {
    /// There is no such chapter, or no link to it is known yet.
    None,
    /// It can be opened.
    Available {
        /// The chapter.
        chapter_id: ChapterId,
    },
    /// It exists, the server does not answer and it is not downloaded.
    NotDownloaded {
        /// The chapter.
        chapter_id: ChapterId,
    },
}

impl From<&model::Neighbour> for ReaderNeighbour {
    fn from(neighbour: &model::Neighbour) -> Self {
        match neighbour {
            model::Neighbour::None => Self::None,
            model::Neighbour::Available(chapter_id) => Self::Available {
                chapter_id: chapter_id.clone(),
            },
            model::Neighbour::NotDownloaded(chapter_id) => Self::NotDownloaded {
                chapter_id: chapter_id.clone(),
            },
        }
    }
}

/// What an opened chapter holds besides its pages.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderBody {
    /// An image chapter: its pages are in the chapter.
    Pages,
    /// A text chapter, parsed.
    Text {
        /// The format the text was written in.
        format: TextFormat,
        /// The document.
        document: TextDocument,
        /// The place to show first: the one the start page of the chapter stands for.
        start: ReaderPlace,
    },
    /// A text chapter that was not parsed.
    TextRefused {
        /// The format the text was written in.
        format: TextFormat,
        /// Why there is no document.
        reason: ReaderTextRefusal,
    },
    /// A document chapter: its file is asked for with `document_file`.
    Document {
        /// PDF or EPUB.
        format: ReaderDocumentFormat,
        /// The size in bytes, when the api gave it.
        size_bytes: Option<u64>,
    },
}

/// A place in a text chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReaderPlace {
    /// The index of the block in the document.
    pub block: u32,
    /// How much of the block is before the place: from 0, its start, to 1000, its end.
    pub thousandths: u16,
}

impl From<ReaderPlace> for model::Place {
    fn from(place: ReaderPlace) -> Self {
        Self {
            block: place.block,
            thousandths: place.thousandths,
        }
    }
}

impl From<model::Place> for ReaderPlace {
    fn from(place: model::Place) -> Self {
        Self {
            block: place.block,
            thousandths: place.thousandths,
        }
    }
}

/// Why a text chapter was not parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderTextRefusal {
    /// The text is larger than 2 MiB.
    TooLarge,
}

/// The format of a document chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderDocumentFormat {
    /// A PDF file.
    Pdf,
    /// An EPUB file.
    Epub,
}

/// Why a document chapter has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ReaderDocumentError {
    /// No chapter is open.
    #[error("no chapter is open")]
    NotLoaded,
    /// The open chapter is not a document chapter.
    #[error("not a document chapter")]
    NotADocument,
    /// The object closed.
    #[error("closed")]
    Closed,
    /// The chapter was loaded again while the file was asked for: ask again for the chapter that is
    /// open now.
    #[error("superseded")]
    Superseded,
    /// The server does not answer, and the document is not downloaded.
    #[error("offline")]
    Offline,
    /// The file is over the maximum size.
    #[error("document too large")]
    TooLarge,
    /// The file did not arrive in time.
    #[error("timeout")]
    Timeout,
    /// The response is not a file of the format of the chapter.
    #[error("not the format")]
    NotTheFormat,
    /// The file cannot be had.
    #[error("no document")]
    Miss,
    /// A shared code: the failure of the request, or the gate refusing the command.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for ReaderDocumentError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<model::DocumentError> for ReaderDocumentError {
    fn from(error: model::DocumentError) -> Self {
        match error {
            model::DocumentError::NotLoaded => Self::NotLoaded,
            model::DocumentError::NotADocument => Self::NotADocument,
            model::DocumentError::Closed => Self::Closed,
            model::DocumentError::Superseded => Self::Superseded,
            model::DocumentError::Offline => Self::Offline,
            model::DocumentError::TooLarge => Self::TooLarge,
            model::DocumentError::Timeout => Self::Timeout,
            model::DocumentError::NotTheFormat => Self::NotTheFormat,
            model::DocumentError::Miss => Self::Miss,
            model::DocumentError::Code(code) => Self::Shared { code },
        }
    }
}

impl From<&model::Body> for ReaderBody {
    fn from(body: &model::Body) -> Self {
        match body {
            model::Body::Pages => Self::Pages,
            model::Body::Text(text) => match &text.document {
                Ok(document) => Self::Text {
                    format: text.format.into(),
                    document: TextDocument::from(&**document),
                    start: text.start.into(),
                },
                Err(model::ParseError::TooLarge) => Self::TextRefused {
                    format: text.format.into(),
                    reason: ReaderTextRefusal::TooLarge,
                },
            },
            model::Body::Document { format, size_bytes } => Self::Document {
                format: match format {
                    gatuno_content::DocumentFormat::Pdf => ReaderDocumentFormat::Pdf,
                    gatuno_content::DocumentFormat::Epub => ReaderDocumentFormat::Epub,
                },
                size_bytes: *size_bytes,
            },
        }
    }
}

/// Why the server's chapter is not ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderNotReady {
    /// The server is still processing the chapter.
    Processing,
    /// Processing failed.
    ProcessingFailed,
}

/// What the reader screen shows.
#[expect(
    clippy::large_enum_variant,
    reason = "a state is made to cross to Kotlin and dropped, never kept in numbers"
)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ReaderState {
    /// The chapter is being opened.
    Loading,
    /// The chapter is open.
    Loaded {
        /// The chapter.
        chapter: ReaderChapter,
    },
    /// The server has not finished the chapter.
    NotReady {
        /// Still processing, or failed.
        reason: ReaderNotReady,
    },
    /// The server does not answer and nothing on this device opens the chapter: not an error.
    /// The screen shows the offline view with Retry; the chapter loads on its own when the
    /// server answers again.
    Offline {
        /// How many Retry tries found the server still not answering, for the screen to
        /// announce "still offline" once per failed try.
        still_offline: u32,
    },
    /// The chapter did not open.
    Failed {
        /// Why, as a shared code.
        code: ErrorCode,
    },
}

/// Why a page has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ReaderPageError {
    /// The chapter has no page at that position, or its text shows no such image.
    #[error("no such page")]
    OutOfRange,
    /// No chapter is open.
    #[error("no chapter is open")]
    NotLoaded,
    /// The object closed.
    #[error("closed")]
    Closed,
    /// The chapter was loaded again while the page was asked for: ask again
    /// for the chapter that is open now.
    #[error("superseded")]
    Superseded,
    /// The server does not answer, and the page is not downloaded.
    #[error("offline")]
    Offline,
    /// The image is over the maximum size.
    #[error("image too large")]
    TooLarge,
    /// The response is not an image.
    #[error("not an image")]
    NotAnImage,
    /// The page cannot be had: draw the placeholder.
    #[error("no page")]
    Miss,
    /// A shared code: the failure of the request, or the gate refusing the command.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for ReaderPageError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<model::PageError> for ReaderPageError {
    fn from(error: model::PageError) -> Self {
        match error {
            model::PageError::OutOfRange => Self::OutOfRange,
            model::PageError::NotLoaded => Self::NotLoaded,
            model::PageError::Closed => Self::Closed,
            model::PageError::Superseded => Self::Superseded,
            model::PageError::Offline => Self::Offline,
            model::PageError::TooLarge => Self::TooLarge,
            model::PageError::NotAnImage => Self::NotAnImage,
            model::PageError::Miss => Self::Miss,
            model::PageError::Code(code) => Self::Shared { code },
        }
    }
}

impl From<model::ContentType> for ReaderContentType {
    fn from(kind: model::ContentType) -> Self {
        match kind {
            model::ContentType::Image => Self::Image,
            model::ContentType::Text => Self::Text,
            model::ContentType::Document => Self::Document,
        }
    }
}

impl From<model::Source> for ReaderSource {
    fn from(source: model::Source) -> Self {
        match source {
            model::Source::Downloaded => Self::Downloaded,
            model::Source::Online => Self::Online,
        }
    }
}

impl From<&model::PageInfo> for ReaderPage {
    fn from(page: &model::PageInfo) -> Self {
        Self {
            position: page.position,
            width: page.width,
            height: page.height,
            blur_hash: page.blur_hash.clone(),
        }
    }
}

impl From<&model::Loaded> for ReaderChapter {
    fn from(loaded: &model::Loaded) -> Self {
        Self {
            chapter_id: loaded.chapter_id.clone(),
            book_id: loaded.book_id.clone(),
            title: loaded.title.clone(),
            book_title: loaded.names.book_title.clone(),
            number: loaded.names.number.clone(),
            content_type: loaded.content_type.into(),
            source: loaded.source.into(),
            pages: loaded.pages.iter().map(ReaderPage::from).collect(),
            start_page: loaded.start_page,
            previous: (&loaded.neighbours.previous).into(),
            next: (&loaded.neighbours.next).into(),
            body: ReaderBody::from(&loaded.body),
            scan_groups: loaded
                .scan_groups
                .iter()
                .map(ReaderScanGroup::from)
                .collect(),
            next_name: loaded.names.next.as_ref().map(ReaderChapterName::from),
        }
    }
}

impl From<model::NotReady> for ReaderNotReady {
    fn from(state: model::NotReady) -> Self {
        match state {
            model::NotReady::Processing => Self::Processing,
            model::NotReady::Failed => Self::ProcessingFailed,
        }
    }
}

impl From<&model::State> for ReaderState {
    fn from(state: &model::State) -> Self {
        match state {
            model::State::Loading => Self::Loading,
            model::State::Loaded(loaded) => Self::Loaded {
                chapter: ReaderChapter::from(loaded),
            },
            model::State::NotReady(reason) => Self::NotReady {
                reason: (*reason).into(),
            },
            model::State::Offline(offline) => Self::Offline {
                still_offline: offline.still_offline,
            },
            model::State::Failed(code) => Self::Failed { code: *code },
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait ReaderStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: ReaderState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn ReaderStateListener>);

impl Listener for StateSink {
    type Value = ReaderState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingState {
    state: watch::Receiver<model::State>,
}

impl Watched for WatchingState {
    type Value = ReaderState;

    fn current(&self) -> ReaderState {
        ReaderState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<ReaderState> {
        self.state.changed().await.ok()?;
        Some(ReaderState::from(&*self.state.borrow_and_update()))
    }
}
