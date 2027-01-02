//! How far a user is in a book (#952): the chapter read last, of how many, and how many are read.
//! One pure function of what `content` cached of the book and of the local rows.

use std::collections::{HashMap, HashSet};

use gatuno_content::{CachedChapter, CachedStanding, LastChapter, ServerRead};
use gatuno_core::{BookId, ChapterId};

use crate::domain::error::ProgressError;
use crate::domain::progress::SyncState;
use crate::domain::user::UserKey;

/// The chapter read last.
#[derive(Debug, Clone, PartialEq)]
pub struct ReachedChapter {
    /// The chapter.
    pub chapter: ChapterId,
    /// Its number, as the server gives it; `None` when this device never saw the chapter.
    pub number: Option<f64>,
    /// Its language, known as the number is.
    pub language: Option<String>,
    /// The number of chapters to show after the number, as in "Ch. N of M". `None` shows the
    /// chapter alone: the total or the number is not known, or the numbering went past the total,
    /// as it does when chapters are missing (the rule of the website).
    pub total: Option<u32>,
}

/// How far a user is in one book. A book with no progress has none.
#[derive(Debug, Clone, PartialEq)]
pub struct BookPosition {
    /// The chapter read last; `None` when only read marks are known.
    pub chapter: Option<ReachedChapter>,
    /// The chapters of the language of that chapter, else of the book: the M of "N of M read".
    pub chapters: Option<u32>,
    /// The chapters read, never above [`BookPosition::chapters`].
    pub read: u32,
}

/// What a card says of how far the reader is in a book (#954).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// The chapter read last: "Ch. N of M", or "Ch. N" with no total.
    Chapter {
        /// Its number.
        number: f64,
        /// [`ReachedChapter::total`].
        total: Option<u32>,
    },
    /// Every chapter is read.
    Finished,
}

impl BookPosition {
    /// What a card says. `None` when there is nothing to say: only some read marks are known, or
    /// this device never saw the chapter reached.
    #[must_use]
    pub fn reading(&self) -> Option<Reading> {
        let finished = self.chapters.is_some_and(|all| all > 0 && self.read >= all);
        finished
            .then_some(Reading::Finished)
            .or_else(|| self.chapter_reading())
    }

    fn chapter_reading(&self) -> Option<Reading> {
        let chapter = self.chapter.as_ref()?;
        Some(Reading::Chapter {
            number: chapter.number?,
            total: chapter.total,
        })
    }
}

/// The positions of books.
pub trait PositionStore {
    /// The position of each of `books` that `user` has progress in, all read at the same moment.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn positions(
        &self,
        user: &UserKey,
        books: &[BookId],
    ) -> Result<HashMap<BookId, BookPosition>, ProgressError>;
}

/// A local progress row or read mark, as far as the position needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    /// The chapter.
    pub chapter: ChapterId,
    /// Whether it waits to be sent.
    pub sync: SyncState,
    /// The number of the last list request when the server took it; `None` for one this device
    /// did not send.
    pub sent: Option<u64>,
}

/// What the position of one book is made of.
#[derive(Debug, Clone, Copy)]
pub struct Known<'data> {
    /// What `content` cached of the book; `None` when it has no row of it.
    pub cached: Option<&'data CachedStanding>,
    /// The progress rows of the book, the most recently saved first.
    pub rows: &'data [Local],
    /// The read marks of the book.
    pub marks: &'data [Local],
}

/// What makes two chapters one: the number, whatever the language, as the server counts them.
/// A chapter this device never saw stands alone.
#[derive(PartialEq, Eq, Hash)]
enum Counted<'data> {
    Number(u64),
    Unseen(&'data ChapterId),
}

impl<'data> Known<'data> {
    /// The position, or `None` for a book with no progress.
    #[must_use]
    pub fn position(&self) -> Option<BookPosition> {
        let reached = self.reached();
        let chapters = self.chapters(reached.as_ref().and_then(|each| each.language.as_deref()));
        let read = chapters.map_or_else(|| self.read(), |all| self.read().min(all));
        let chapter = reached.map(|each| beside(each, chapters));
        (chapter.is_some() || read > 0).then_some(BookPosition {
            chapter,
            chapters,
            read,
        })
    }

    /// Whether the list of the server cannot have `local`: it waits to be sent, or the server
    /// took it after the list that was stored last had been asked for. A row that was sent is
    /// the device's to show until a later list arrives, by the rule of the read marks (#991).
    fn is_unlisted(&self, local: &Local) -> bool {
        let asked = self.cached.and_then(|cached| cached.reading_asked);
        let after = |sent: u64| asked.is_none_or(|asked| asked <= sent);
        local.sync == SyncState::Unsynced || local.sent.is_some_and(after)
    }

    /// The chapter of the newest row that the list of the server cannot have, else of the
    /// server, else of the newest row. Its `total` is left for [`Known::position`].
    fn reached(&self) -> Option<ReachedChapter> {
        let unsent = self.rows.iter().find(|row| self.is_unlisted(row));
        unsent
            .map(|row| self.local(&row.chapter))
            .or_else(|| self.server_last().map(of_server))
            .or_else(|| self.rows.first().map(|row| self.local(&row.chapter)))
    }

    fn server_last(&self) -> Option<&'data LastChapter> {
        self.cached?.list.reading.as_ref()?.last_chapter.as_ref()
    }

    fn cached_chapters(&self) -> &'data [CachedChapter] {
        self.cached.map_or(&[], |cached| &cached.chapters)
    }

    fn cached_chapter(&self, chapter: &ChapterId) -> Option<&'data CachedChapter> {
        let mut all = self.cached_chapters().iter();
        all.find(|each| each.chapter_id == *chapter)
    }

    /// The chapter of a local row, with what is known of it here.
    fn local(&self, chapter: &ChapterId) -> ReachedChapter {
        let seen = self
            .cached_chapter(chapter)
            .map(|each| (each.index, &each.language_code));
        let named = || self.named_by_the_server(chapter);
        let found = seen.or_else(named);
        ReachedChapter {
            chapter: chapter.clone(),
            number: found.map(|(number, _)| number),
            language: found.map(|(_, language)| language.clone()),
            total: None,
        }
    }

    /// The number and the language of `chapter`, when it is the server's last one.
    fn named_by_the_server(&self, chapter: &ChapterId) -> Option<(f64, &'data String)> {
        let last = self.server_last()?;
        (last.chapter_id == *chapter).then_some((last.index, &last.language_code))
    }

    /// The chapters of `language`, else of the book. A count of 0 is "not known".
    fn chapters(&self, language: Option<&str>) -> Option<u32> {
        let cached = self.cached?;
        let counts = cached.list.chapters_per_language.as_deref();
        let of_language = counts
            .unwrap_or_default()
            .iter()
            .find(|each| Some(each.language.as_str()) == language);
        of_language
            .map(|each| each.count)
            .or(cached.total_chapters)
            .filter(|count| *count > 0)
    }

    fn counted(&self, chapter: &'data ChapterId) -> Counted<'data> {
        self.cached_chapter(chapter)
            .map_or(Counted::Unseen(chapter), |each| number_of(each.index))
    }

    /// The count of the server and the marks it cannot have counted that are not in its list. With no
    /// count of the server, which a guest never has, the chapters this device knows are read.
    fn read(&self) -> u32 {
        let server = self.cached.and_then(|cached| cached.list.reading.as_ref());
        server.map_or_else(
            || self.read_here(),
            |server| server.chapters_read.saturating_add(self.waiting_beyond()),
        )
    }

    /// The chapters the list of the server marked read.
    fn listed(&self) -> HashSet<Counted<'data>> {
        self.cached_chapters()
            .iter()
            .filter(|each| each.server_read == ServerRead::Read)
            .map(|each| number_of(each.index))
            .collect()
    }

    fn read_here(&self) -> u32 {
        let mut all = self.listed();
        all.extend(self.marks.iter().map(|mark| self.counted(&mark.chapter)));
        count(all.len())
    }

    /// The chapters of the marks the count of the server cannot have.
    fn waiting_beyond(&self) -> u32 {
        let listed = self.listed();
        let waiting = self.marks.iter().filter(|mark| self.is_unlisted(mark));
        let more: HashSet<_> = waiting
            .map(|mark| self.counted(&mark.chapter))
            .filter(|each| !listed.contains(each))
            .collect();
        count(more.len())
    }
}

/// `reached` with the total to show after its number: `chapters`, unless the number is past it
/// or either is not known.
fn beside(reached: ReachedChapter, chapters: Option<u32>) -> ReachedChapter {
    let holds = |all: &u32| {
        reached
            .number
            .is_some_and(|number| number <= f64::from(*all))
    };
    ReachedChapter {
        total: chapters.filter(holds),
        ..reached
    }
}

const fn number_of<'data>(index: f64) -> Counted<'data> {
    Counted::Number(index.to_bits())
}

fn count(many: usize) -> u32 {
    u32::try_from(many).unwrap_or(u32::MAX)
}

fn of_server(last: &LastChapter) -> ReachedChapter {
    ReachedChapter {
        chapter: last.chapter_id.clone(),
        number: Some(last.index),
        language: Some(last.language_code.clone()),
        total: None,
    }
}
