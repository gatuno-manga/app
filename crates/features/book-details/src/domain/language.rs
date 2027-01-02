//! The languages of a book and the one the user chose to see (#1044): what is offered, which
//! chapters are of it, and how many of them are read. Pure functions of what this device knows.

use std::collections::{HashMap, HashSet};

use gatuno_content::{Chapter, ChapterKind, ServerRead};
use gatuno_core::ChapterId;
use gatuno_progress::{ChapterProgress, Completion};

use crate::domain::ports::Reads;

/// One language the filter offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageOption {
    /// The language, as the server names it.
    pub code: String,
    /// Its chapters, when the server counts them.
    pub chapters: Option<u32>,
}

/// What the filter offers for a book whose list says `available` and whose details count
/// `counted`: nothing for a book in one language; else the languages with most chapters first.
#[must_use]
pub fn offered(available: &[String], counted: &[(String, u32)]) -> Vec<LanguageOption> {
    if available.len() < 2 {
        return Vec::new();
    }
    let mut found: Vec<LanguageOption> = available
        .iter()
        .map(|code| LanguageOption {
            code: code.clone(),
            chapters: count_of(counted, code),
        })
        .collect();
    found.sort_by(|left, right| {
        right
            .chapters
            .cmp(&left.chapters)
            .then_with(|| left.code.cmp(&right.code))
    });
    found
}

/// The chapters of `code`, when `counted` says; a count of 0 is "not known".
#[must_use]
pub fn count_of(counted: &[(String, u32)], code: &str) -> Option<u32> {
    let found = counted.iter().find(|(each, _)| each == code);
    found.map(|(_, count)| *count).filter(|count| *count > 0)
}

#[derive(Debug, Clone)]
struct Tongue {
    language: String,
    /// None for a chapter known by its language alone.
    kind: Option<ChapterKind>,
}

/// The language of each chapter this screen has seen, loaded now or not, and which ones the
/// server says are read.
#[derive(Debug, Clone, Default)]
pub struct Tongues {
    languages: HashMap<ChapterId, Tongue>,
    read: HashSet<ChapterId>,
}

impl Tongues {
    /// Takes what `chapters` say.
    pub fn learn<'data>(&mut self, chapters: impl IntoIterator<Item = &'data Chapter>) {
        chapters.into_iter().for_each(|each| self.take(each));
    }

    /// Takes that `chapter` is of `language`, from an answer that says no more of it.
    pub fn name(&mut self, chapter: &ChapterId, language: &str) {
        let tongue = || Tongue {
            language: language.to_owned(),
            kind: None,
        };
        self.languages.entry(chapter.clone()).or_insert_with(tongue);
    }

    fn take(&mut self, chapter: &Chapter) {
        let tongue = Tongue {
            language: chapter.language_code.clone(),
            kind: Some(chapter.kind),
        };
        self.languages.insert(chapter.chapter_id.clone(), tongue);
        let chapter_id = &chapter.chapter_id;
        let _changed = match chapter.server_read {
            ServerRead::Read => self.read.insert(chapter_id.clone()),
            ServerRead::Unread => self.read.remove(chapter_id),
            ServerRead::Unknown => false,
        };
    }

    fn is_far(&self, row: &ChapterProgress) -> bool {
        let kind = self
            .languages
            .get(&row.chapter)
            .and_then(|tongue| tongue.kind);
        row.completion == Completion::Completed || kind.is_some_and(|kind| row.counts_as_read(kind))
    }

    /// Whether the language of `chapter` is known.
    #[must_use]
    pub fn knows(&self, chapter: &ChapterId) -> bool {
        self.languages.contains_key(chapter)
    }

    /// Whether `chapter` is known to be of `language`.
    #[must_use]
    pub fn is_of(&self, chapter: &ChapterId, language: &str) -> bool {
        self.languages
            .get(chapter)
            .is_some_and(|tongue| tongue.language == language)
    }

    /// How many chapters of `language` are read: by the server, by a mark of this device or by
    /// its progress.
    #[must_use]
    pub fn read_in(&self, language: &str, reads: &Reads) -> u32 {
        let marks = reads.marks.iter().map(|mark| &mark.chapter);
        let far = reads.progress.iter().filter(|row| self.is_far(row));
        let read: HashSet<&ChapterId> = self
            .read
            .iter()
            .chain(marks)
            .chain(far.map(|row| &row.chapter))
            .filter(|chapter| self.is_of(chapter, language))
            .collect();
        u32::try_from(read.len()).unwrap_or(u32::MAX)
    }
}
