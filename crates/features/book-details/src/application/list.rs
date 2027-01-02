//! The chapter list as its pages arrive.

use std::collections::HashSet;
use std::sync::Arc;

use gatuno_content::{Chapter, ChapterPage, ContentError, Loaded};
use gatuno_core::ChapterId;

use crate::domain::{Paging, Run, Source, failure_of, source_of};

/// The chapters loaded and where the paging stands. A clone shares the chapters.
#[derive(Debug, Clone)]
pub(super) struct List {
    pub(super) chapters: Arc<Vec<Chapter>>,
    pub(super) cursor: Option<String>,
    pub(super) source: Option<Source>,
    pub(super) paging: Paging,
    /// How many pages it is made of.
    pages: usize,
    /// How many languages the book has chapters in.
    languages: usize,
}

impl List {
    pub(super) fn empty() -> Self {
        Self {
            chapters: Arc::default(),
            cursor: None,
            source: None,
            paging: Paging::Loading,
            pages: 0,
            languages: 0,
        }
    }

    /// Goes on to the next page when the last one brought nothing: there are still the `held` chapters
    /// of before, so the person would see no change. The cursor to load, none when the list stands,
    /// also when the server names the page it just answered, `asked`, as the next one.
    pub(super) fn beyond_repeats(&mut self, held: usize, asked: Option<&str>) -> Option<String> {
        let repeats = self.paging == Paging::More && self.chapters.len() == held;
        let onward = |next: &String| repeats && Some(next.as_str()) != asked;
        let next = self.cursor.clone().filter(onward)?;
        self.paging = match held {
            0 => Paging::Loading,
            _ => Paging::LoadingMore,
        };
        Some(next)
    }

    /// Takes the answer to a page.
    pub(super) fn append(&mut self, loaded: Result<Loaded<ChapterPage>, ContentError>) {
        match loaded {
            Ok(found) => self.take(found),
            Err(error) => self.paging = Paging::Failed(failure_of(error)),
        }
    }

    /// Adds a page. A chapter already in the list is not added again, so a list that shifted
    /// between two pages repeats no row. One page from the cache makes the whole list a cached
    /// one: it is never reported as whole.
    fn take(&mut self, found: Loaded<ChapterPage>) {
        let page = found.value;
        let source = match self.source {
            Some(held) if held.is_saved() => held,
            _ => source_of(found.origin),
        };
        self.source = Some(source);
        self.paging = paging_after(page.next_cursor.as_ref(), source);
        self.cursor = page.next_cursor;
        self.pages = self.pages.saturating_add(1);
        self.languages = self.languages.max(page.available_languages.len());
        self.extend(page.chapters);
    }

    fn extend(&mut self, chapters: Vec<Chapter>) {
        let held: HashSet<ChapterId> = self
            .chapters
            .iter()
            .map(|each| each.chapter_id.clone())
            .collect();
        let new = chapters
            .into_iter()
            .filter(|each| !held.contains(&each.chapter_id));
        Arc::make_mut(&mut self.chapters).extend(new);
    }

    /// What the places of the chapters say. The cache holds what this device saw, with gaps. The
    /// cursor of the server is an index alone, so a page boundary between two languages of the
    /// same index loses the second one: a list of several languages has no gap only in its first
    /// page.
    pub(super) const fn run(&self) -> Run {
        let split = self.languages > 1 && self.pages > 1;
        match self.source {
            Some(Source::Server) if !split => Run::Unbroken,
            _ => Run::Gapped,
        }
    }
}

/// Gives the row of `fresh` the status the server just answered for it.
pub(super) fn correct(list: &mut List, fresh: &Chapter) {
    let mut rows = Arc::make_mut(&mut list.chapters).iter_mut();
    if let Some(row) = rows.find(|each| each.chapter_id == fresh.chapter_id) {
        row.status = fresh.status;
    }
}

/// Where the paging stands after a page: only the server says that a list is whole.
const fn paging_after(cursor: Option<&String>, source: Source) -> Paging {
    match (cursor, source) {
        (Some(_), _) => Paging::More,
        (None, Source::Server) => Paging::End,
        (None, Source::Cache | Source::Limited) => Paging::Cached,
    }
}

#[cfg(test)]
mod tests {
    use gatuno_content::{ChapterPage, Origin};

    use super::{List, Loaded, Paging, Run, Source};

    fn page(next: Option<&str>, origin: Origin, languages: &[&str]) -> Loaded<ChapterPage> {
        let value = ChapterPage {
            chapters: Vec::new(),
            next_cursor: next.map(str::to_owned),
            available_languages: languages.iter().map(|&each| each.to_owned()).collect(),
        };
        Loaded { value, origin }
    }

    #[test]
    fn a_cached_page_followed_by_a_server_page_is_never_reported_as_whole() {
        let mut list = List::empty();
        list.take(page(Some("next"), Origin::Cache, &["en"]));
        assert_eq!(list.paging, Paging::More);
        list.take(page(None, Origin::Server, &["en"]));
        assert_eq!(list.paging, Paging::Cached);
        assert_eq!(list.source, Some(Source::Cache));
        assert_eq!(list.run(), Run::Gapped);
    }

    #[test]
    fn server_pages_only_end_the_list() {
        let mut list = List::empty();
        list.take(page(Some("next"), Origin::Server, &["en"]));
        assert_eq!(list.run(), Run::Unbroken);
        list.take(page(None, Origin::Server, &["en"]));
        assert_eq!(list.paging, Paging::End);
        assert_eq!(list.source, Some(Source::Server));
        assert_eq!(list.run(), Run::Unbroken);
    }

    #[test]
    fn a_page_boundary_in_a_list_of_two_languages_can_hide_a_chapter() {
        let mut list = List::empty();
        list.take(page(Some("next"), Origin::Server, &["en", "pt-BR"]));
        assert_eq!(list.run(), Run::Unbroken);
        list.take(page(None, Origin::Server, &["en", "pt-BR"]));
        assert_eq!(list.run(), Run::Gapped);
    }
}
