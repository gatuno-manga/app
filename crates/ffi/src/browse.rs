//! `UniFFI` bindings of the `gatuno-browse` crate (#445, #577, #578).
//!
//! The books list screen: [`Browse::open`] builds a [`BrowseScreen`] from the destination. It has
//! a state stream, which a late subscriber starts with the current state of, and the commands
//! search, sort, load more, refresh and Retry, those of the filter sheet and its chips, the layout
//! and the launch intent. Rust owns the search debounce, the pages and the
//! reloads; no logic is here, only records, enums and the mapping of the typed failures. No
//! message string and no Boolean field crosses, and every name is prefixed so that none is
//! generated as `List`, `Map`, `Set`, `Result` or `Error`.
//!
//! The sort is [`BrowseListSort`], not `BrowseSort`: the app tier already exports the sorts of a
//! launch intent under that name, and the app tier maps one to the other variant by variant. The
//! same holds for [`BrowseLaunch`] and the `LaunchIntent` of a destination.

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_browse::domain::{self as model, Sort};
use gatuno_content::{Book, BookType, Logic, Named, Publication, PublicationOperator};
use gatuno_core::{BookId, ErrorCode};
use gatuno_progress::Reading;
use gatuno_store::{MigrationSet, Migrations};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::progress::CardReading;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `browse` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Browse {
    inner: gatuno_browse::Browse,
    gate: Gate,
}

impl Feature for Browse {
    fn migrations() -> Option<MigrationSet> {
        Some(gatuno_browse::Browse::set())
    }

    /// Over the store, `content`, the session whose scope the list is held under, the client
    /// whose reachability it follows and the runtime its screens load on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_browse::Wiring {
            database: over.capabilities.store.database(),
            content: over.domains.content.inner(),
            progress: over.domains.progress.inner(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_browse::Browse::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Browse {
    /// The screen of the books list: a guest can open it. It loads on its own and returns at once
    /// with the loading state, before any I/O; the caller finishes it when the screen leaves the
    /// back stack.
    ///
    /// `launch` is the intent of the destination. `applied_launch` is the
    /// [`BrowseState::applied_launch`] the caller saved from the object before this one, `None`
    /// when there was none: after process death the destination comes back with the same intent,
    /// and an intent whose nonce was applied is not applied again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(
        &self,
        launch: Option<BrowseLaunch>,
        applied_launch: Option<u64>,
    ) -> Result<Arc<BrowseScreen>, ErrorCode> {
        self.gate.enter()?;
        let screen = self.inner.open(model::Opening {
            query: model::Query::default(),
            launch: launch.map(model::Launch::from),
            applied: applied_launch,
        });
        Ok(Arc::new(BrowseScreen {
            screen,
            gate: self.gate.clone(),
        }))
    }
}

/// The eight sorts of the books list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseListSort {
    /// Added, newest first.
    AddedNewest,
    /// Added, oldest first.
    AddedOldest,
    /// Title, A to Z.
    TitleAscending,
    /// Title, Z to A.
    TitleDescending,
    /// Updated, newest first.
    UpdatedNewest,
    /// Updated, oldest first.
    UpdatedOldest,
    /// Published, newest first.
    PublishedNewest,
    /// Published, oldest first.
    PublishedOldest,
}

impl From<BrowseListSort> for Sort {
    fn from(sort: BrowseListSort) -> Self {
        match sort {
            BrowseListSort::AddedNewest => Self::AddedNewest,
            BrowseListSort::AddedOldest => Self::AddedOldest,
            BrowseListSort::TitleAscending => Self::TitleAscending,
            BrowseListSort::TitleDescending => Self::TitleDescending,
            BrowseListSort::UpdatedNewest => Self::UpdatedNewest,
            BrowseListSort::UpdatedOldest => Self::UpdatedOldest,
            BrowseListSort::PublishedNewest => Self::PublishedNewest,
            BrowseListSort::PublishedOldest => Self::PublishedOldest,
        }
    }
}

impl From<Sort> for BrowseListSort {
    fn from(sort: Sort) -> Self {
        match sort {
            Sort::AddedNewest => Self::AddedNewest,
            Sort::AddedOldest => Self::AddedOldest,
            Sort::TitleAscending => Self::TitleAscending,
            Sort::TitleDescending => Self::TitleDescending,
            Sort::UpdatedNewest => Self::UpdatedNewest,
            Sort::UpdatedOldest => Self::UpdatedOldest,
            Sort::PublishedNewest => Self::PublishedNewest,
            Sort::PublishedOldest => Self::PublishedOldest,
        }
    }
}

/// What the list is asked for.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseQuery {
    /// The search text, as typed.
    pub search: String,
    /// The sort.
    pub sort: BrowseListSort,
}

impl From<&model::Query> for BrowseQuery {
    fn from(query: &model::Query) -> Self {
        Self {
            search: query.search.clone(),
            sort: query.sort.into(),
        }
    }
}

/// What kind of book it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseBookType {
    /// A Japanese comic.
    Manga,
    /// A Korean comic.
    Manhwa,
    /// A Chinese comic.
    Manhua,
    /// A text book.
    Book,
    /// Anything else.
    Other,
}

impl From<BookType> for BrowseBookType {
    fn from(kind: BookType) -> Self {
        match kind {
            BookType::Manga => Self::Manga,
            BookType::Manhwa => Self::Manhwa,
            BookType::Manhua => Self::Manhua,
            BookType::Book => Self::Book,
            BookType::Other => Self::Other,
        }
    }
}

impl From<BrowseBookType> for BookType {
    fn from(kind: BrowseBookType) -> Self {
        match kind {
            BrowseBookType::Manga => Self::Manga,
            BrowseBookType::Manhwa => Self::Manhwa,
            BrowseBookType::Manhua => Self::Manhua,
            BrowseBookType::Book => Self::Book,
            BrowseBookType::Other => Self::Other,
        }
    }
}

/// A book of the list, with what a card shows.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BrowseBook {
    /// The id.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// The description, for the list layout.
    pub description: Option<String>,
    /// Where the cover is, a path of the server or a URL, for the image resource of the cover.
    pub cover: Option<String>,
    /// The kind of book, when the server gave it.
    pub book_type: Option<BrowseBookType>,
    /// The year of publication, when the server gave it.
    pub publication_year: Option<u32>,
    /// How many chapters the book has, when the server gave it.
    pub total_chapters: Option<u32>,
    /// What the card says of the reading; `None` for a book with no progress (`BOOK-C24`).
    #[uniffi(default = None)]
    pub reading: Option<CardReading>,
}

impl BrowseBook {
    fn over(book: &Book, readings: &HashMap<BookId, Reading>) -> Self {
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            description: book.description.clone(),
            cover: book.cover.clone(),
            book_type: book.book_type.map(BrowseBookType::from),
            publication_year: book.publication,
            total_chapters: book.total_chapters,
            reading: readings.get(&book.book_id).copied().map(CardReading::from),
        }
    }
}

/// Why a page was not loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseFailure {
    /// The server cannot be reached and nothing on this device answers.
    Offline,
    /// The request failed with a shared code.
    Failed {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Failure> for BrowseFailure {
    fn from(failure: model::Failure) -> Self {
        match failure {
            model::Failure::Offline => Self::Offline,
            model::Failure::Code(code) => Self::Failed { code },
        }
    }
}

/// Whether the list has a page after the last one loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseMore {
    /// Load more appends the next page.
    Available,
    /// There is a next page, but the last ones had only books the sensitive-content setting
    /// hides, so the list stopped asking on its own. The screen offers load more as an action,
    /// also when no book is listed, and does not call it on a scroll.
    OnRequest,
    /// The last page is loaded.
    Exhausted,
}

impl From<model::More> for BrowseMore {
    fn from(more: model::More) -> Self {
        match more {
            model::More::Available => Self::Available,
            model::More::OnRequest => Self::OnRequest,
            model::More::Exhausted => Self::Exhausted,
        }
    }
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseLoad {
    /// The first books load and none is shown.
    Loading,
    /// The first page loads again and the books of the last answer stay.
    Refreshing,
    /// Nothing is loading.
    Ready {
        /// Whether a next page exists.
        more: BrowseMore,
    },
    /// The next page loads.
    LoadingMore,
    /// The next page failed: the books stay and Retry asks for it again.
    AppendFailed {
        /// Why.
        failure: BrowseFailure,
    },
    /// The first page failed, or a later one while no book is listed.
    Failed {
        /// Why.
        failure: BrowseFailure,
    },
}

impl From<model::Load> for BrowseLoad {
    fn from(load: model::Load) -> Self {
        match load {
            model::Load::Loading => Self::Loading,
            model::Load::Refreshing => Self::Refreshing,
            model::Load::Ready(more) => Self::Ready { more: more.into() },
            model::Load::LoadingMore => Self::LoadingMore,
            model::Load::AppendFailed(failure) => Self::AppendFailed {
                failure: failure.into(),
            },
            model::Load::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// Where the listed books come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseSource {
    /// The server.
    Server,
    /// This device: only the books it has seen, with a local total. With filters applied, a book
    /// that was never opened can be missing.
    Device,
}

impl From<model::Source> for BrowseSource {
    fn from(source: model::Source) -> Self {
        match source {
            model::Source::Server => Self::Server,
            model::Source::Cache => Self::Device,
        }
    }
}

/// What the list says of being offline. It stays during a refresh or a Retry, until the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseOfflineNotice {
    /// The books are those saved on this device.
    SavedBooks,
    /// They are, and the last of them is listed.
    EndOfSavedBooks,
    /// No saved book matches the query.
    NoMatch,
    /// No book was ever saved on this device: the offline view, whose Retry is busy while the
    /// load is [`BrowseLoad::Loading`].
    NothingSaved,
    /// The books are of the server, which stopped answering: load more does nothing. The action
    /// of the note is [`BrowseScreen::refresh`].
    PagingPaused,
}

impl From<model::Notice> for BrowseOfflineNotice {
    fn from(notice: model::Notice) -> Self {
        match notice {
            model::Notice::Saved => Self::SavedBooks,
            model::Notice::EndOfSaved => Self::EndOfSavedBooks,
            model::Notice::NoMatch => Self::NoMatch,
            model::Notice::NothingSaved => Self::NothingSaved,
            model::Notice::PagingPaused => Self::PagingPaused,
        }
    }
}

/// How the year of a book compares to the year of the filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseYearOperator {
    /// Before the year.
    Before,
    /// After the year.
    After,
    /// Equal to the year.
    Equal,
    /// The year or before.
    BeforeOrEqual,
    /// The year or after.
    AfterOrEqual,
}

impl From<BrowseYearOperator> for PublicationOperator {
    fn from(value: BrowseYearOperator) -> Self {
        match value {
            BrowseYearOperator::Before => Self::Before,
            BrowseYearOperator::After => Self::After,
            BrowseYearOperator::Equal => Self::Equal,
            BrowseYearOperator::BeforeOrEqual => Self::AtMost,
            BrowseYearOperator::AfterOrEqual => Self::AtLeast,
        }
    }
}

impl From<PublicationOperator> for BrowseYearOperator {
    fn from(value: PublicationOperator) -> Self {
        match value {
            PublicationOperator::Before => Self::Before,
            PublicationOperator::After => Self::After,
            PublicationOperator::Equal => Self::Equal,
            PublicationOperator::AtMost => Self::BeforeOrEqual,
            PublicationOperator::AtLeast => Self::AfterOrEqual,
        }
    }
}

/// How the chosen tags or authors combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseLogic {
    /// Every one.
    All,
    /// Any one.
    Any,
}

impl From<BrowseLogic> for Logic {
    fn from(value: BrowseLogic) -> Self {
        match value {
            BrowseLogic::All => Self::All,
            BrowseLogic::Any => Self::Any,
        }
    }
}

impl From<Logic> for BrowseLogic {
    fn from(value: Logic) -> Self {
        match value {
            Logic::All => Self::All,
            Logic::Any => Self::Any,
        }
    }
}

/// A sensitive-content class of the filter. The names are those of the server, not text to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseSensitiveClass {
    /// A book with no class.
    Safe,
    /// The class "Ecchi".
    Ecchi,
    /// The class "Gore".
    Gore,
}

impl From<BrowseSensitiveClass> for model::SensitiveClass {
    fn from(value: BrowseSensitiveClass) -> Self {
        match value {
            BrowseSensitiveClass::Safe => Self::Safe,
            BrowseSensitiveClass::Ecchi => Self::Ecchi,
            BrowseSensitiveClass::Gore => Self::Gore,
        }
    }
}

impl From<model::SensitiveClass> for BrowseSensitiveClass {
    fn from(value: model::SensitiveClass) -> Self {
        match value {
            model::SensitiveClass::Safe => Self::Safe,
            model::SensitiveClass::Ecchi => Self::Ecchi,
            model::SensitiveClass::Gore => Self::Gore,
        }
    }
}

/// Whether an option of the filter is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowsePick {
    /// The list is filtered by it.
    Chosen,
    /// It is not part of the filter.
    Off,
}

impl From<BrowsePick> for model::Pick {
    fn from(value: BrowsePick) -> Self {
        match value {
            BrowsePick::Chosen => Self::Chosen,
            BrowsePick::Off => Self::Off,
        }
    }
}

/// Whether a tag is chosen: it is never included and excluded at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseTagPick {
    /// The books must have it.
    Included,
    /// The books must not have it.
    Excluded,
    /// It is not part of the filter.
    Off,
}

impl From<BrowseTagPick> for model::TagPick {
    fn from(value: BrowseTagPick) -> Self {
        match value {
            BrowseTagPick::Included => Self::Included,
            BrowseTagPick::Excluded => Self::Excluded,
            BrowseTagPick::Off => Self::Off,
        }
    }
}

/// One change of the filter draft.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseFilterEdit {
    /// The year of publication.
    Year {
        /// The year, `None` for no year filter; 0 and more than 9999 are none too, and
        /// [`BrowseFilterSheet::refused_year`] then says so.
        year: Option<u32>,
    },
    /// How the year compares.
    YearOperator {
        /// The operator.
        operator: BrowseYearOperator,
    },
    /// A book type.
    Type {
        /// The type.
        book_type: BrowseBookType,
        /// Whether it is chosen.
        pick: BrowsePick,
    },
    /// A tag.
    Tag {
        /// The id of the option.
        label_id: String,
        /// Whether it is chosen, and how.
        pick: BrowseTagPick,
    },
    /// How the included tags combine.
    IncludedTagLogic {
        /// All or any.
        logic: BrowseLogic,
    },
    /// How the excluded tags combine: with `Any`, a book with one of them is left out.
    ExcludedTagLogic {
        /// All or any.
        logic: BrowseLogic,
    },
    /// An author.
    Author {
        /// The id of the option.
        label_id: String,
        /// Whether the author is chosen.
        pick: BrowsePick,
    },
    /// How the authors combine.
    AuthorLogic {
        /// All or any.
        logic: BrowseLogic,
    },
    /// A sensitive-content class.
    Sensitive {
        /// The class.
        sensitive: BrowseSensitiveClass,
        /// Whether it is chosen.
        pick: BrowsePick,
    },
}

impl From<BrowseFilterEdit> for model::FilterEdit {
    fn from(edit: BrowseFilterEdit) -> Self {
        use BrowseFilterEdit as Edit;
        match edit {
            Edit::Year { year } => Self::Year(year),
            Edit::YearOperator { operator } => Self::Operator(operator.into()),
            Edit::Type { book_type, pick } => Self::Type(book_type.into(), pick.into()),
            Edit::Tag { label_id, pick } => Self::Tag(label_id, pick.into()),
            Edit::IncludedTagLogic { logic } => Self::TagLogic(logic.into()),
            Edit::ExcludedTagLogic { logic } => Self::ExcludedTagLogic(logic.into()),
            Edit::Author { label_id, pick } => Self::Author(label_id, pick.into()),
            Edit::AuthorLogic { logic } => Self::AuthorLogic(logic.into()),
            Edit::Sensitive { sensitive, pick } => Self::Sensitive(sensitive.into(), pick.into()),
        }
    }
}

/// A tag or an author of the filter.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseLabel {
    /// The id.
    pub label_id: String,
    /// The name, `None` while the list that has it is not known or when it is not in it.
    pub name: Option<String>,
}

impl From<&model::Label> for BrowseLabel {
    fn from(label: &model::Label) -> Self {
        Self {
            label_id: label.label_id.clone(),
            name: label.name.clone(),
        }
    }
}

impl From<BrowseLabel> for model::Label {
    fn from(label: BrowseLabel) -> Self {
        Self {
            label_id: label.label_id,
            name: label.name,
        }
    }
}

/// One value the list is filtered by: a chip.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseActiveFilter {
    /// A book type.
    Type {
        /// The type.
        book_type: BrowseBookType,
    },
    /// The year of publication.
    Year {
        /// The year.
        year: u32,
        /// How the year of a book compares to it.
        operator: BrowseYearOperator,
    },
    /// An included tag.
    IncludedTag {
        /// The tag.
        tag: BrowseLabel,
    },
    /// An excluded tag.
    ExcludedTag {
        /// The tag.
        tag: BrowseLabel,
    },
    /// An author.
    Author {
        /// The author.
        author: BrowseLabel,
    },
    /// A sensitive-content class.
    Sensitive {
        /// The class.
        sensitive: BrowseSensitiveClass,
    },
}

impl From<&model::ActiveFilter> for BrowseActiveFilter {
    fn from(active: &model::ActiveFilter) -> Self {
        use model::ActiveFilter as Active;
        match active {
            Active::Type(kind) => Self::Type {
                book_type: (*kind).into(),
            },
            Active::Year(found) => Self::Year {
                year: found.year,
                operator: found.operator.into(),
            },
            Active::IncludedTag(tag) => Self::IncludedTag { tag: tag.into() },
            Active::ExcludedTag(tag) => Self::ExcludedTag { tag: tag.into() },
            Active::Author(author) => Self::Author {
                author: author.into(),
            },
            Active::Sensitive(class) => Self::Sensitive {
                sensitive: (*class).into(),
            },
        }
    }
}

impl From<BrowseActiveFilter> for model::ActiveFilter {
    fn from(active: BrowseActiveFilter) -> Self {
        use BrowseActiveFilter as Active;
        match active {
            Active::Type { book_type } => Self::Type(book_type.into()),
            Active::Year { year, operator } => Self::Year(Publication {
                year,
                operator: operator.into(),
            }),
            Active::IncludedTag { tag } => Self::IncludedTag(tag.into()),
            Active::ExcludedTag { tag } => Self::ExcludedTag(tag.into()),
            Active::Author { author } => Self::Author(author.into()),
            Active::Sensitive { sensitive } => Self::Sensitive(sensitive.into()),
        }
    }
}

/// An option of a tag or author filter.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseFilterOption {
    /// The id, which the edits of the draft take.
    pub label_id: String,
    /// The name.
    pub name: String,
}

impl From<&Named> for BrowseFilterOption {
    fn from(named: &Named) -> Self {
        Self {
            label_id: named.identifier.clone(),
            name: named.name.clone(),
        }
    }
}

/// The options of a tag or author filter.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseFilterOptions {
    /// They are loading.
    Loading,
    /// The options.
    Ready {
        /// In the order of the server.
        options: Vec<BrowseFilterOption>,
    },
    /// They were not loaded. `Offline` is "not saved on this device".
    Failed {
        /// Why.
        failure: BrowseFailure,
    },
}

impl From<&model::Options> for BrowseFilterOptions {
    fn from(options: &model::Options) -> Self {
        match options {
            model::Options::Loading => Self::Loading,
            model::Options::Ready(found) => Self::Ready {
                options: found.iter().map(BrowseFilterOption::from).collect(),
            },
            model::Options::Failed(failure) => Self::Failed {
                failure: (*failure).into(),
            },
        }
    }
}

/// The draft of the filter.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseFilterDraft {
    /// The year of publication.
    pub year: Option<u32>,
    /// How the year compares, also while there is no year.
    pub year_operator: BrowseYearOperator,
    /// The chosen book types.
    pub book_types: Vec<BrowseBookType>,
    /// The ids of the included tags.
    pub included_tags: Vec<String>,
    /// How the included tags combine.
    pub included_tag_logic: BrowseLogic,
    /// The ids of the excluded tags.
    pub excluded_tags: Vec<String>,
    /// How the excluded tags combine.
    pub excluded_tag_logic: BrowseLogic,
    /// The ids of the authors.
    pub authors: Vec<String>,
    /// How the authors combine.
    pub author_logic: BrowseLogic,
    /// The chosen sensitive-content classes.
    pub sensitive: Vec<BrowseSensitiveClass>,
}

impl From<&model::Filter> for BrowseFilterDraft {
    fn from(filter: &model::Filter) -> Self {
        let types = filter.types.iter().copied();
        let classes = filter.sensitive.iter().copied();
        Self {
            year: filter.year,
            year_operator: filter.operator.into(),
            book_types: types.map(BrowseBookType::from).collect(),
            included_tags: filter.tags.ids.clone(),
            included_tag_logic: filter.tags.logic.into(),
            excluded_tags: filter.excluded_tags.ids.clone(),
            excluded_tag_logic: filter.excluded_tags.logic.into(),
            authors: filter.authors.ids.clone(),
            author_logic: filter.authors.logic.into(),
            sensitive: classes.map(BrowseSensitiveClass::from).collect(),
        }
    }
}

/// The filter sheet while it is open.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseFilterSheet {
    /// The draft, which the list does not follow until Apply.
    pub draft: BrowseFilterDraft,
    /// The values of the draft with their names; empty is an empty draft, with nothing to clear.
    pub chosen: Vec<BrowseActiveFilter>,
    /// The tags to choose from.
    pub tags: BrowseFilterOptions,
    /// The authors to choose from.
    pub authors: BrowseFilterOptions,
    /// The sensitive-content classes to choose from; empty while the setting hides sensitive
    /// content.
    pub sensitive: Vec<BrowseSensitiveClass>,
    /// The year of the last [`BrowseFilterEdit::Year`], while it is not one the filter takes (1 to
    /// 9999): the field shows it as an error. The draft then has no year, and Apply applies none.
    #[uniffi(default = None)]
    pub refused_year: Option<u32>,
    /// Grows whenever `tags` or `authors` changes: with
    /// [`BrowseScreen::subscribe_state_without_options`], what says that
    /// [`BrowseScreen::filter_options`] has something new.
    #[uniffi(default = 0)]
    pub options_revision: u64,
}

/// How the options of the filter cross with a state.
type CrossOptions = fn(&model::Options) -> BrowseFilterOptions;

fn sheet_with(sheet: &model::Sheet, cross: CrossOptions) -> BrowseFilterSheet {
    let classes = sheet.classes.iter().copied();
    BrowseFilterSheet {
        draft: BrowseFilterDraft::from(&sheet.draft),
        chosen: sheet.chosen.iter().map(BrowseActiveFilter::from).collect(),
        tags: cross(&sheet.tags),
        authors: cross(&sheet.authors),
        sensitive: classes.map(BrowseSensitiveClass::from).collect(),
        refused_year: sheet.refused_year,
        options_revision: sheet.options_revision,
    }
}

/// The options as they are.
fn with_list(options: &model::Options) -> BrowseFilterOptions {
    options.into()
}

/// The options as they are, except that the list of [`BrowseFilterOptions::Ready`] is left empty.
fn without_list(options: &model::Options) -> BrowseFilterOptions {
    match options {
        model::Options::Ready(_) => BrowseFilterOptions::Ready {
            options: Vec::new(),
        },
        model::Options::Loading | model::Options::Failed(_) => BrowseFilterOptions::from(options),
    }
}

/// The options of the filter sheet, asked for apart from the state
/// ([`BrowseScreen::filter_options`]).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseFilterLists {
    /// The [`BrowseFilterSheet::options_revision`] they belong to.
    pub options_revision: u64,
    /// The tags to choose from.
    pub tags: BrowseFilterOptions,
    /// The authors to choose from.
    pub authors: BrowseFilterOptions,
}

impl From<&model::Sheet> for BrowseFilterLists {
    fn from(sheet: &model::Sheet) -> Self {
        Self {
            options_revision: sheet.options_revision,
            tags: BrowseFilterOptions::from(&sheet.tags),
            authors: BrowseFilterOptions::from(&sheet.authors),
        }
    }
}

/// The layout of the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseLayoutMode {
    /// Cards in columns.
    Grid,
    /// One row per book.
    Rows,
    /// Covers in columns.
    CoverOnly,
}

impl From<BrowseLayoutMode> for model::LayoutMode {
    fn from(value: BrowseLayoutMode) -> Self {
        match value {
            BrowseLayoutMode::Grid => Self::Grid,
            BrowseLayoutMode::Rows => Self::List,
            BrowseLayoutMode::CoverOnly => Self::CoverOnly,
        }
    }
}

impl From<model::LayoutMode> for BrowseLayoutMode {
    fn from(value: model::LayoutMode) -> Self {
        match value {
            model::LayoutMode::Grid => Self::Grid,
            model::LayoutMode::List => Self::Rows,
            model::LayoutMode::CoverOnly => Self::CoverOnly,
        }
    }
}

/// The layout choice of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BrowseLayout {
    /// The layout.
    pub mode: BrowseLayoutMode,
    /// The columns of the grid and the covers on a window below medium width, 1 to 4.
    pub columns: u32,
}

impl From<model::Layout> for BrowseLayout {
    fn from(layout: model::Layout) -> Self {
        Self {
            mode: layout.mode.into(),
            columns: layout.columns.count(),
        }
    }
}

/// What a launch intent puts the focus on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseFocus {
    /// The search field.
    Search,
}

impl From<BrowseFocus> for model::LaunchFocus {
    fn from(value: BrowseFocus) -> Self {
        match value {
            BrowseFocus::Search => Self::Search,
        }
    }
}

impl From<model::LaunchFocus> for BrowseFocus {
    fn from(value: model::LaunchFocus) -> Self {
        match value {
            model::LaunchFocus::Search => Self::Search,
        }
    }
}

/// A launch intent: what another screen asks the books list to do. A part that is `None` leaves
/// the list as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BrowseLaunch {
    /// The number of the opening it belongs to. The caller mints one per opening of the
    /// destination, also when the intent is equal to the one before, and sends the same one when
    /// it sends the same opening again. Only the nonce applied last is compared: nonces need not
    /// grow, and an older one is a new opening.
    pub nonce: u64,
    /// What to focus.
    pub focus: Option<BrowseFocus>,
    /// The sort to preset.
    pub sort: Option<BrowseListSort>,
}

impl From<BrowseLaunch> for model::Launch {
    fn from(launch: BrowseLaunch) -> Self {
        Self {
            nonce: launch.nonce,
            focus: launch.focus.map(model::LaunchFocus::from),
            sort: launch.sort.map(Sort::from),
        }
    }
}

/// A focus the screen has to give, until it says [`BrowseScreen::focus_taken`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BrowseFocusRequest {
    /// The nonce of the intent that asked for it.
    pub nonce: u64,
    /// What to focus.
    pub target: BrowseFocus,
}

impl From<model::FocusRequest> for BrowseFocusRequest {
    fn from(request: model::FocusRequest) -> Self {
        Self {
            nonce: request.nonce,
            target: request.target.into(),
        }
    }
}

/// What the books list screen shows.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BrowseState {
    /// The query the list answers: it changes at once, before its books arrive.
    pub query: BrowseQuery,
    /// The books loaded so far, in order.
    pub books: Vec<BrowseBook>,
    /// How many books match. In a search it can count books the sensitive-content setting
    /// hides.
    pub total: u32,
    /// Where the list is in loading.
    pub load: BrowseLoad,
    /// Where the books come from, `None` until an answer came.
    pub source: Option<BrowseSource>,
    /// What the list says of being offline, `None` when it has nothing to say.
    pub offline_notice: Option<BrowseOfflineNotice>,
    /// The values the list is filtered by, one per chip.
    pub active_filters: Vec<BrowseActiveFilter>,
    /// How many there are, for the filter action.
    pub active_filter_count: u32,
    /// The filter sheet, while it is open.
    pub filter_sheet: Option<BrowseFilterSheet>,
    /// The layout choice of the device, `None` for the moment until it is read.
    pub layout: Option<BrowseLayout>,
    /// The focus a launch intent asked for, until the screen took it.
    pub focus: Option<BrowseFocusRequest>,
    /// The nonce of the last launch intent applied. The screen saves it and gives it to
    /// [`Browse::open`] after process death.
    pub applied_launch: Option<u64>,
}

impl From<&model::State> for BrowseState {
    fn from(state: &model::State) -> Self {
        state_with(state, with_list)
    }
}

fn state_with(state: &model::State, cross: CrossOptions) -> BrowseState {
    let sheet = state.sheet.as_ref();
    BrowseState {
        query: BrowseQuery::from(&state.query),
        books: (state.books.iter())
            .map(|book| BrowseBook::over(book, &state.readings))
            .collect(),
        total: state.total,
        load: state.load.into(),
        source: state.source.map(BrowseSource::from),
        offline_notice: state.notice.map(BrowseOfflineNotice::from),
        active_filters: state.active.iter().map(BrowseActiveFilter::from).collect(),
        active_filter_count: u32::try_from(state.active.len()).unwrap_or(u32::MAX),
        filter_sheet: sheet.map(|sheet| sheet_with(sheet, cross)),
        layout: state.layout.map(BrowseLayout::from),
        focus: state.focus.map(BrowseFocusRequest::from),
        applied_launch: state.applied_launch,
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait BrowseStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: BrowseState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn BrowseStateListener>);

impl Listener for StateSink {
    type Value = BrowseState;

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
    cross: CrossOptions,
}

impl Watched for WatchingState {
    type Value = BrowseState;

    fn current(&self) -> BrowseState {
        state_with(&self.state.borrow(), self.cross)
    }

    async fn changed(&mut self) -> Option<BrowseState> {
        self.state.changed().await.ok()?;
        Some(state_with(&self.state.borrow_and_update(), self.cross))
    }
}

/// The screen object of the books list. Kotlin gets it from [`Browse::open`] and finishes it when
/// the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct BrowseScreen {
    screen: gatuno_browse::application::Screen,
    gate: Gate,
}

#[uniffi::export]
impl BrowseScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<BrowseState, ErrorCode> {
        self.gate.enter()?;
        // Mapped from the borrow: a copy of every whole book first would be for nothing.
        Ok(BrowseState::from(&*self.screen.watch().borrow()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn BrowseStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
            cross: with_list,
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// As [`Self::subscribe_state`], for a server with thousands of tags or authors: a `Ready` of
    /// [`BrowseFilterSheet::tags`] and [`BrowseFilterSheet::authors`] always has an empty list, so
    /// a change of the draft does not copy them. The lists come from [`Self::filter_options`], to
    /// be asked for when [`BrowseFilterSheet::options_revision`] is another than the one held.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state_without_options(
        &self,
        listener: Arc<dyn BrowseStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
            cross: without_list,
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// The tags and authors of the open filter sheet, `None` while it is closed. It reads memory
    /// only, but copies both lists, so not on the main thread. They can be newer than the last
    /// state told: lists of another revision than that of the state are not shown with it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn filter_options(&self) -> Result<Option<BrowseFilterLists>, ErrorCode> {
        self.gate.enter()?;
        let state = self.screen.watch();
        let sheet = state.borrow().sheet.clone();
        Ok(sheet.as_ref().map(BrowseFilterLists::from))
    }

    /// Sets the search text: the list empties at once and page 1 of the search loads after a
    /// pause in typing. An answer to an older text never shows.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI hands a string over as an owned value"
    )]
    pub fn search(&self, text: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.search(&text);
        Ok(())
    }

    /// Sets the sort and loads page 1 again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn sort(&self, sort: BrowseListSort) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.sort(sort.into());
        Ok(())
    }

    /// Appends the next page, when the list is ready and has one.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn load_more(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.load_more();
        Ok(())
    }

    /// Loads page 1 again, keeping the books until it arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn refresh(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.refresh();
        Ok(())
    }

    /// Asks again for the page that failed.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Opens the filter sheet on a draft of the applied filter, and loads the tags and authors. With
    /// the sheet open it does nothing, so the draft survives a change of the sheet's form.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_filters(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.open_filters();
        Ok(())
    }

    /// Changes the draft. A tag, an author or a class that is not on offer cannot be chosen.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn edit_filter(&self, edit: BrowseFilterEdit) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.edit_filter(&edit.into());
        Ok(())
    }

    /// Empties the draft. The list follows on Apply.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn clear_filters(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.clear_filters();
        Ok(())
    }

    /// Closes the filter sheet and forgets the draft.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn cancel_filters(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.cancel_filters();
        Ok(())
    }

    /// Closes the filter sheet and loads page 1 with the draft, when it asks for other books.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn apply_filters(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.apply_filters();
        Ok(())
    }

    /// Takes an applied value out and loads page 1 again: the remove action of a chip.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn remove_filter(&self, active: BrowseActiveFilter) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.remove_filter(&active.into());
        Ok(())
    }

    /// Asks again for the tags or the authors that failed.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry_filter_options(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry_options();
        Ok(())
    }

    /// Sets the layout of the device.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_layout(&self, mode: BrowseLayoutMode) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_layout(mode.into());
        Ok(())
    }

    /// Sets the column count of the device; a count outside 1 to 4 is the nearest one allowed.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_columns(&self, columns: u32) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_columns(model::Columns::new(columns));
        Ok(())
    }

    /// Applies a launch intent to the open list, unless its nonce is the one applied last. The
    /// search and the filter stay.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn launch(&self, launch: BrowseLaunch) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.launch(launch.into());
        Ok(())
    }

    /// The screen gave the focus the intent `nonce` asked for, so the state asks for it no more.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn focus_taken(&self, nonce: u64) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.focus_taken(nonce);
        Ok(())
    }

    /// Ends the watches and drops the request in flight; every later command does nothing. Not
    /// named `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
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

#[cfg(test)]
mod tests {
    use gatuno_browse::domain::{
        ActiveFilter, Failure, Filter, FilterEdit, Label, LaunchFocus, Load, More, Notice, Options,
        Query, SensitiveClass, Sheet, Source, State, TagPick,
    };
    use gatuno_content::{Book, BookType, Logic, Named, Publication, PublicationOperator};
    use gatuno_core::{BookId, ErrorCode};

    use super::{
        BrowseActiveFilter, BrowseBook, BrowseFailure, BrowseFilterEdit, BrowseFilterLists,
        BrowseFilterOptions, BrowseFocus, BrowseLaunch, BrowseListSort, BrowseLoad, BrowseLogic,
        BrowseMore, BrowseOfflineNotice, BrowseQuery, BrowseSensitiveClass, BrowseSource,
        BrowseState, BrowseTagPick, BrowseYearOperator, Sort, state_with, without_list,
    };

    #[test]
    fn a_chip_goes_out_and_comes_back_as_the_same_value() {
        let label = |name: &str| Label {
            label_id: name.to_lowercase(),
            name: Some(name.to_owned()),
        };
        let year = Publication {
            year: 1997,
            operator: PublicationOperator::AtMost,
        };
        let chips = [
            ActiveFilter::Type(BookType::Manhwa),
            ActiveFilter::Year(year),
            ActiveFilter::IncludedTag(label("Drama")),
            ActiveFilter::ExcludedTag(label("Gore")),
            ActiveFilter::Author(label("Otomo")),
            ActiveFilter::Sensitive(SensitiveClass::Ecchi),
        ];
        let across = chips
            .iter()
            .map(|chip| ActiveFilter::from(BrowseActiveFilter::from(chip)));
        assert_eq!(across.collect::<Vec<_>>(), chips);
    }

    #[test]
    fn a_book_crosses_with_the_description_its_row_shows() {
        let book = Book {
            book_id: BookId::new("123e4567-e89b-12d3-a456-426614174000").expect("id"),
            title: "Akira".to_owned(),
            description: Some("Neo-Tokyo".to_owned()),
            cover: None,
            cover_metadata: None,
            book_type: None,
            publication: None,
            original_language: None,
            total_chapters: None,
            created_at: None,
            updated_at: None,
            relations: None,
            list_progress: gatuno_content::ListProgress::default(),
        };
        let across = BrowseBook::over(&book, &std::collections::HashMap::default());
        assert_eq!(across.description.as_deref(), Some("Neo-Tokyo"));
    }

    #[test]
    fn the_year_operators_that_include_the_year_do_not_cross() {
        let at_most = BrowseYearOperator::from(PublicationOperator::AtMost);
        assert_eq!(at_most, BrowseYearOperator::BeforeOrEqual);
        let at_least = BrowseYearOperator::from(PublicationOperator::AtLeast);
        assert_eq!(at_least, BrowseYearOperator::AfterOrEqual);
    }

    #[test]
    fn the_two_tag_logics_and_the_tag_states_do_not_cross() {
        let logic = BrowseLogic::Any;
        let included = FilterEdit::from(BrowseFilterEdit::IncludedTagLogic { logic });
        assert_eq!(included, FilterEdit::TagLogic(Logic::Any));
        let excluded = FilterEdit::from(BrowseFilterEdit::ExcludedTagLogic { logic });
        assert_eq!(excluded, FilterEdit::ExcludedTagLogic(Logic::Any));
        let tag = FilterEdit::from(BrowseFilterEdit::Tag {
            label_id: "t1".to_owned(),
            pick: BrowseTagPick::Excluded,
        });
        assert_eq!(tag, FilterEdit::Tag("t1".to_owned(), TagPick::Excluded));
    }

    #[test]
    fn the_sheet_and_the_count_of_the_chips_cross_with_the_state() {
        let mut draft = Filter::default();
        draft.edit(&FilterEdit::Tag("t1".to_owned(), TagPick::Included));
        draft.edit(&FilterEdit::Tag("t2".to_owned(), TagPick::Excluded));
        let mut state = State::opening(Query::default());
        state.active = vec![ActiveFilter::Type(BookType::Book); 2];
        state.sheet = Some(Sheet {
            draft,
            chosen: Vec::new(),
            tags: Options::Failed(Failure::Offline),
            authors: Options::Loading,
            classes: vec![SensitiveClass::Safe],
            refused_year: Some(10_000),
            options_revision: 3,
        });
        let state = BrowseState::from(&state);
        assert_eq!(state.active_filter_count, 2);
        let sheet = state.filter_sheet.expect("open");
        assert_eq!(sheet.draft.included_tags, ["t1"]);
        assert_eq!(sheet.draft.excluded_tags, ["t2"]);
        let failure = BrowseFailure::Offline;
        assert_eq!(sheet.tags, BrowseFilterOptions::Failed { failure });
        assert_eq!(sheet.authors, BrowseFilterOptions::Loading);
        assert_eq!(sheet.sensitive, [BrowseSensitiveClass::Safe]);
        assert_eq!(sheet.refused_year, Some(10_000));
    }

    #[test]
    fn the_options_cross_apart_from_the_state_under_the_same_revision() {
        let tag = Named {
            identifier: "t1".to_owned(),
            name: "Drama".to_owned(),
        };
        let sheet = Sheet {
            draft: Filter::default(),
            chosen: Vec::new(),
            tags: Options::Ready(vec![tag].into()),
            authors: Options::Failed(Failure::Offline),
            classes: Vec::new(),
            refused_year: None,
            options_revision: 3,
        };
        let lists = BrowseFilterLists::from(&sheet);
        let mut state = State::opening(Query::default());
        state.sheet = Some(sheet);
        let whole = BrowseState::from(&state).filter_sheet.expect("open");
        assert_eq!((&whole.tags, &whole.authors), (&lists.tags, &lists.authors));
        let light = state_with(&state, without_list);
        let light = light.filter_sheet.expect("open");
        let options = Vec::new();
        assert_eq!(light.tags, BrowseFilterOptions::Ready { options });
        assert_eq!(light.authors, lists.authors, "a failure still crosses");
        assert_eq!(light.options_revision, lists.options_revision);
    }

    #[test]
    fn a_launch_keeps_its_nonce_and_its_parts() {
        let launch = gatuno_browse::domain::Launch::from(BrowseLaunch {
            nonce: 9,
            focus: Some(BrowseFocus::Search),
            sort: Some(BrowseListSort::UpdatedNewest),
        });
        let parts = (launch.nonce, launch.focus, launch.sort);
        let wanted = (9, Some(LaunchFocus::Search), Some(Sort::UpdatedNewest));
        assert_eq!(parts, wanted);
    }

    #[test]
    fn every_sort_maps_both_ways() {
        let across: Vec<Sort> = Sort::ALL
            .into_iter()
            .map(|sort| Sort::from(BrowseListSort::from(sort)))
            .collect();
        assert_eq!(across, Sort::ALL);
    }

    #[test]
    fn a_failure_keeps_its_code() {
        let load = Load::AppendFailed(Failure::Code(ErrorCode::ServerError));
        assert_eq!(
            BrowseLoad::from(load),
            BrowseLoad::AppendFailed {
                failure: BrowseFailure::Failed {
                    code: ErrorCode::ServerError
                }
            }
        );
        assert_eq!(
            BrowseLoad::from(Load::Ready(More::Exhausted)),
            BrowseLoad::Ready {
                more: BrowseMore::Exhausted
            }
        );
    }

    #[test]
    fn the_opening_state_is_loading_with_the_default_query() {
        let state = BrowseState::from(&gatuno_browse::domain::State::opening(Query::default()));
        assert_eq!(state.load, BrowseLoad::Loading);
        assert!(state.books.is_empty());
        assert_eq!(
            state.query,
            BrowseQuery {
                search: String::new(),
                sort: BrowseListSort::AddedNewest
            }
        );
    }

    #[test]
    fn the_source_and_each_offline_notice_cross_as_themselves() {
        let mut state = State::opening(Query::default());
        assert_eq!(BrowseState::from(&state).offline_notice, None);
        assert_eq!(BrowseState::from(&state).source, None);
        state.source = Some(Source::Cache);
        assert_eq!(BrowseState::from(&state).source, Some(BrowseSource::Device));
        let notices = [
            (Notice::Saved, BrowseOfflineNotice::SavedBooks),
            (Notice::EndOfSaved, BrowseOfflineNotice::EndOfSavedBooks),
            (Notice::NoMatch, BrowseOfflineNotice::NoMatch),
            (Notice::NothingSaved, BrowseOfflineNotice::NothingSaved),
            (Notice::PagingPaused, BrowseOfflineNotice::PagingPaused),
        ];
        let across = notices.map(|(notice, _)| BrowseOfflineNotice::from(notice));
        assert_eq!(across, notices.map(|(_, crossed)| crossed));
        state.notice = Some(Notice::NoMatch);
        let crossed = BrowseState::from(&state).offline_notice;
        assert_eq!(crossed, Some(BrowseOfflineNotice::NoMatch));
    }
}
