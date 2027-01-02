//! The state of the home screen: four sections and what the page as a whole says.
//!
//! No message string and no Boolean field: each answer is a variant.

use std::collections::{HashMap, HashSet};

use gatuno_content::{Book, BookType};
use gatuno_core::{BookId, ErrorCode};
use gatuno_progress::Reading;

/// How many books the featured carousel holds (`HOME-C2`).
pub const FEATURED_BOOKS: usize = 5;
/// How many books latest updates and recently added hold (`HOME-C6`, `HOME-C7`).
pub const SECTION_BOOKS: u32 = 12;
/// How many books continue reading holds (`HOME-C8`).
pub const CONTINUE_BOOKS: usize = gatuno_progress::RECENT_BOOKS_LIMIT;

/// What a card of the home needs of a book. The books themselves belong to `content`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeBook {
    /// The id.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// The description, which the featured slide shows.
    pub description: Option<String>,
    /// The URL of the cover.
    pub cover: Option<String>,
    /// The kind of book.
    pub book_type: Option<BookType>,
    /// How many chapters the book has.
    pub total_chapters: Option<u32>,
}

impl From<&Book> for HomeBook {
    fn from(book: &Book) -> Self {
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            description: book.description.clone(),
            cover: book.cover.clone(),
            book_type: book.book_type,
            total_chapters: book.total_chapters,
        }
    }
}

/// The field a section is ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortField {
    /// When the server last changed the book.
    UpdatedAt,
    /// When the server first saw the book.
    CreatedAt,
}

/// The direction of a sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortDirection {
    /// Smallest first.
    Ascending,
    /// Largest first: the newest.
    Descending,
}

/// How a section is ordered, as plain values: "View all" opens the books list sorted the same
/// way without this crate knowing that list (`HOME-C6`, `HOME-C7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sort {
    /// The field.
    pub field: SortField,
    /// The direction.
    pub direction: SortDirection,
}

impl Sort {
    /// Latest updates: the update date, newest first.
    pub const LATEST_UPDATES: Self = Self {
        field: SortField::UpdatedAt,
        direction: SortDirection::Descending,
    };
    /// Recently added: the creation date, newest first.
    pub const RECENTLY_ADDED: Self = Self {
        field: SortField::CreatedAt,
        direction: SortDirection::Descending,
    };
}

/// What a section shows (`HOME-C10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visibility {
    /// The first load has not ended: skeletons. A section is never loading again after it
    /// ends, except when the books it holds stop being valid (another user, another value of
    /// the sensitive-content setting).
    Loading,
    /// It has books.
    Shown,
    /// It has no book and is not loading: the section, header included, is not drawn.
    Hidden,
}

/// Why the last load of a section failed (`HOME-G3`). The books it already had are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionError {
    /// The server does not answer and nothing is saved on this device to answer from.
    Offline,
    /// Any other failure.
    Failed(ErrorCode),
}

/// Whether the load that can clear the error of a section runs: the Loading look of its Retry
/// (`HOME-G3`, `HOME-O2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retry {
    /// No load runs, or the section has no error.
    Idle,
    /// The section says an error and is being loaded again, by Retry, a reload or a reconnect.
    Running,
}

/// One section of the home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Whether it is loading, shown or hidden.
    pub visibility: Visibility,
    /// The books, in order, each once: the screen draws them under their ids.
    pub books: Vec<HomeBook>,
    /// Why the last load failed, until a load ends well.
    pub error: Option<SectionError>,
    /// Whether what failed is being loaded again.
    pub retry: Retry,
    /// How the section is ordered, when the order is a sort of the book list.
    pub sort: Option<Sort>,
}

impl Section {
    /// A section whose first load has not ended.
    #[must_use]
    pub const fn loading(sort: Option<Sort>) -> Self {
        Self {
            visibility: Visibility::Loading,
            books: Vec::new(),
            error: None,
            retry: Retry::Idle,
            sort,
        }
    }

    /// A section that has nothing to load.
    #[must_use]
    pub const fn hidden(sort: Option<Sort>) -> Self {
        Self {
            visibility: Visibility::Hidden,
            books: Vec::new(),
            error: None,
            retry: Retry::Idle,
            sort,
        }
    }

    /// The section after a load that ended well: its books are `books`.
    #[must_use]
    pub fn loaded(self, books: Vec<HomeBook>) -> Self {
        let books = each_once(books);
        Self {
            visibility: visible(&books),
            books,
            error: None,
            retry: Retry::Idle,
            sort: self.sort,
        }
    }

    /// The section after a load that failed: the books it had stay, and it says why. A section
    /// that never had any stays hidden (`HOME-C10`).
    #[must_use]
    pub fn failed(self, error: SectionError) -> Self {
        Self {
            visibility: visible(&self.books),
            error: Some(error),
            retry: Retry::Idle,
            ..self
        }
    }

    /// The section while its load runs, with the books that are saved: they stand in for the
    /// skeletons of a first load, and a section that is past it keeps what it shows.
    #[must_use]
    pub fn meanwhile(self, saved: Vec<HomeBook>) -> Self {
        match self.visibility {
            Visibility::Loading => self.keeping(saved),
            Visibility::Shown | Visibility::Hidden => self,
        }
    }

    /// The section with `saved` as the books that stay if its load fails; as it is when none is
    /// saved.
    #[must_use]
    pub fn keeping(self, saved: Vec<HomeBook>) -> Self {
        let books = each_once(saved);
        match books.as_slice() {
            [] => self,
            _ => Self {
                visibility: Visibility::Shown,
                books,
                ..self
            },
        }
    }

    /// A load starts: a section with an error is being retried, and the error stays until the
    /// load ends. Answers whether that changed the section.
    pub fn retried(&mut self) -> bool {
        let before = self.retry;
        self.retry = self.error.map_or(Retry::Idle, |_| Retry::Running);
        self.retry != before
    }

    /// The server is away: a list that keeps its books for want of an answer of it is no failure
    /// any more. Answers whether that changed the section.
    fn go_offline(&mut self) -> bool {
        let unanswered = self.error == Some(SectionError::Failed(ErrorCode::Transient));
        let excused = unanswered && !self.books.is_empty();
        self.error = self.error.filter(|_| !excused);
        self.retry = self.error.map_or(Retry::Idle, |_| self.retry);
        excused
    }
}

/// `books` without the later ones of an id that came before.
fn each_once(mut books: Vec<HomeBook>) -> Vec<HomeBook> {
    let mut seen = HashSet::new();
    books.retain(|book| seen.insert(book.book_id.clone()));
    books
}

const fn visible(books: &[HomeBook]) -> Visibility {
    if books.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Shown
    }
}

/// What the page as a whole says, for the screen to choose between the sections, the empty
/// view and the error view (the frames of #440).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// Latest updates or recently added has not ended its first load, or both are empty and
    /// continue reading has not ended its own.
    Loading,
    /// There is something to show.
    Ready,
    /// The server answered and has no book, and the person has none to continue.
    Empty,
    /// The server does not answer and neither list has anything saved (`HOME-O2`).
    OfflineNothingSaved,
    /// A list failed with nothing to keep, for a reason other than the server not answering.
    /// The code is the one of the first list that failed so (latest updates first).
    Failed(ErrorCode),
}

/// The state of the home screen.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The first books of latest updates, for the carousel (`HOME-C2`). It has never an error nor
    /// a retry: latest updates says them, for they are one request.
    pub featured: Section,
    /// The 12 most recently updated books.
    pub latest_updates: Section,
    /// The 12 most recently added books.
    pub recently_added: Section,
    /// The books the user is reading, a guest too.
    pub continue_reading: Section,
    /// What the card of each book of the sections says of the reading (`HOME-C21`), for the user
    /// of the session. A book that is not in it says nothing.
    pub readings: HashMap<BookId, Reading>,
    /// What the page says.
    pub status: Status,
}

impl State {
    /// The state of a screen just built: both lists loading, and continue reading loading for a
    /// signed-in user and hidden for a guest until something of theirs is found (`HOME-C8`).
    #[must_use]
    pub fn first(continue_reading: Section) -> Self {
        let latest = Some(Sort::LATEST_UPDATES);
        let mut state = Self {
            featured: Section::loading(latest),
            latest_updates: Section::loading(latest),
            recently_added: Section::loading(Some(Sort::RECENTLY_ADDED)),
            continue_reading,
            readings: HashMap::new(),
            status: Status::Loading,
        };
        state.settle();
        state
    }

    /// The books of all the sections, whose readings are asked for together.
    #[must_use]
    pub fn book_ids(&self) -> Vec<BookId> {
        // Featured is a part of latest updates.
        let sections = [
            &self.latest_updates,
            &self.recently_added,
            &self.continue_reading,
        ];
        let books = sections.iter().flat_map(|section| &section.books);
        let mut seen = HashSet::new();
        books
            .filter(|book| seen.insert(&book.book_id))
            .map(|book| book.book_id.clone())
            .collect()
    }

    /// A load of the two lists starts. Answers whether that changed the state.
    pub fn retry_lists(&mut self) -> bool {
        let latest = self.latest_updates.retried();
        let recent = self.recently_added.retried();
        latest || recent
    }

    /// The server is away. Answers whether that changed the state.
    pub fn go_offline(&mut self) -> bool {
        let latest = self.latest_updates.go_offline();
        let recent = self.recently_added.go_offline();
        let continuing = self.continue_reading.go_offline();
        latest || recent || continuing
    }

    /// Puts the result of the two list loads in the state, featured with it.
    pub fn put_lists(&mut self, latest: Section, recent: Section) {
        self.featured = featured_of(&latest);
        self.latest_updates = latest;
        self.recently_added = recent;
        self.settle();
    }

    /// Puts the result of the continue reading load in the state.
    pub fn put_continue(&mut self, section: Section) {
        self.continue_reading = section;
        self.settle();
    }

    /// Back to the first load for the three list sections, for a change of the rule that
    /// chose their books.
    pub fn restart_lists(&mut self) {
        let continue_reading = self.continue_reading.clone();
        let readings = std::mem::take(&mut self.readings);
        *self = Self {
            readings,
            ..Self::first(continue_reading)
        };
    }

    fn settle(&mut self) {
        self.status = status_of(self);
    }
}

fn featured_of(latest: &Section) -> Section {
    Section {
        visibility: latest.visibility,
        books: latest.books.iter().take(FEATURED_BOOKS).cloned().collect(),
        error: None,
        retry: Retry::Idle,
        sort: latest.sort,
    }
}

fn status_of(state: &State) -> Status {
    let lists = [&state.latest_updates, &state.recently_added];
    let nothing = |section: &&Section| section.books.is_empty();
    if lists
        .iter()
        .any(|section| section.visibility == Visibility::Loading)
    {
        Status::Loading
    } else if !state.continue_reading.books.is_empty() || !lists.iter().all(nothing) {
        Status::Ready
    } else if state.continue_reading.visibility == Visibility::Loading {
        // Continue reading may still give the page something to show, so the page does not say
        // "empty" or "offline" yet and flip to ready.
        Status::Loading
    } else {
        quiet(lists.map(|section| section.error))
    }
}

/// The status of a home with nothing to show, from what the two lists said: a failure is told
/// before an offline miss, and a page with no error is the one the server left empty. A page is
/// never left blank without a reason.
fn quiet(errors: [Option<SectionError>; 2]) -> Status {
    let failure = errors.iter().flatten().find_map(|error| match error {
        SectionError::Offline => None,
        SectionError::Failed(code) => Some(*code),
    });
    match failure {
        Some(code) => Status::Failed(code),
        None if errors.iter().any(Option::is_some) => Status::OfflineNothingSaved,
        None => Status::Empty,
    }
}
