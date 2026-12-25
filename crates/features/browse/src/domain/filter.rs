//! The filter of the list (`BOOK-C5`): a typed value, the edits of its draft and its active list.

use std::ops::RangeInclusive;

use gatuno_content::{BookType, IdFilter, ListQuery, Logic, Publication, PublicationOperator};

use crate::domain::labels::{Label, Names};

/// The last year the filter takes. The server refuses a year of 0 and has no use for five digits.
pub const LAST_YEAR: u32 = 9999;

/// The years the filter takes.
const YEARS: RangeInclusive<u32> = 1..=LAST_YEAR;

/// The book types, in the order the filter offers and lists them.
const TYPES: [BookType; 5] = [
    BookType::Manga,
    BookType::Manhwa,
    BookType::Manhua,
    BookType::Book,
    BookType::Other,
];

/// The sensitive-content classes the filter offers, the three of v0.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SensitiveClass {
    /// A book with no class at all.
    Safe,
    /// The class "Ecchi".
    Ecchi,
    /// The class "Gore".
    Gore,
}

impl SensitiveClass {
    /// Every class, in the order the filter offers and lists them.
    pub const ALL: [Self; 3] = [Self::Safe, Self::Ecchi, Self::Gore];

    /// The name the API takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::Ecchi => "Ecchi",
            Self::Gore => "Gore",
        }
    }
}

/// Whether an option of the filter is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    /// The list is filtered by it.
    Chosen,
    /// It is not part of the filter.
    Off,
}

/// Whether a tag is chosen. A tag has one state, so it is never included and excluded at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagPick {
    /// The books must have it.
    Included,
    /// The books must not have it.
    Excluded,
    /// It is not part of the filter.
    Off,
}

/// One change of the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterEdit {
    /// The year of publication; `None` is no year filter. Neither is 0 or more than [`LAST_YEAR`],
    /// which the draft refuses ([`Draft::refused_year`]).
    Year(Option<u32>),
    /// How the year compares.
    Operator(PublicationOperator),
    /// A book type.
    Type(BookType, Pick),
    /// A tag, by its id.
    Tag(String, TagPick),
    /// Whether the books must have every included tag or any.
    TagLogic(Logic),
    /// Whether the books must lack the excluded tags all together or each of them.
    ExcludedTagLogic(Logic),
    /// An author, by the id.
    Author(String, Pick),
    /// Whether the books must have every author or any.
    AuthorLogic(Logic),
    /// A sensitive-content class.
    Sensitive(SensitiveClass, Pick),
}

/// One applied filter value: a chip of the list (`BOOK-C6`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveFilter {
    /// A book type.
    Type(BookType),
    /// The year of publication.
    Year(Publication),
    /// An included tag.
    IncludedTag(Label),
    /// An excluded tag.
    ExcludedTag(Label),
    /// An author.
    Author(Label),
    /// A sensitive-content class.
    Sensitive(SensitiveClass),
}

/// The filter of the list, applied or a draft. Every list holds each value once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// The year of publication, 1 to [`LAST_YEAR`].
    pub year: Option<u32>,
    /// How the year compares; it is kept while there is no year.
    pub operator: PublicationOperator,
    /// The book types; none means every type.
    pub types: Vec<BookType>,
    /// The tags the books must have.
    pub tags: IdFilter,
    /// The tags the books must not have.
    pub excluded_tags: IdFilter,
    /// The authors the books must have.
    pub authors: IdFilter,
    /// The sensitive-content classes; none means every class.
    pub sensitive: Vec<SensitiveClass>,
}

impl Default for Filter {
    /// No filter, with the operator and the logics the server defaults to.
    fn default() -> Self {
        Self {
            year: None,
            operator: PublicationOperator::Equal,
            types: Vec::new(),
            tags: IdFilter::none(Logic::All),
            excluded_tags: IdFilter::none(Logic::Any),
            authors: IdFilter::none(Logic::All),
            sensitive: Vec::new(),
        }
    }
}

impl Filter {
    /// Makes one change.
    pub fn edit(&mut self, edit: &FilterEdit) {
        match edit {
            FilterEdit::Year(year) => self.year = year.filter(|year| YEARS.contains(year)),
            FilterEdit::Operator(operator) => self.operator = *operator,
            FilterEdit::Type(kind, pick) => choose(&mut self.types, &TYPES, (*kind, *pick)),
            FilterEdit::Tag(tag, pick) => self.pick_tag(tag, *pick),
            FilterEdit::TagLogic(logic) => self.tags.logic = *logic,
            FilterEdit::ExcludedTagLogic(logic) => self.excluded_tags.logic = *logic,
            FilterEdit::Author(author, pick) => pick_id(&mut self.authors, author, *pick),
            FilterEdit::AuthorLogic(logic) => self.authors.logic = *logic,
            FilterEdit::Sensitive(class, pick) => self.pick_class(*class, *pick),
        }
    }

    fn pick_class(&mut self, class: SensitiveClass, pick: Pick) {
        choose(&mut self.sensitive, &SensitiveClass::ALL, (class, pick));
    }

    fn pick_tag(&mut self, tag: &str, pick: TagPick) {
        let (included, excluded) = match pick {
            TagPick::Included => (Pick::Chosen, Pick::Off),
            TagPick::Excluded => (Pick::Off, Pick::Chosen),
            TagPick::Off => (Pick::Off, Pick::Off),
        };
        pick_id(&mut self.tags, tag, included);
        pick_id(&mut self.excluded_tags, tag, excluded);
    }

    /// Takes the value of a chip out, whatever name the chip has. A value that is not part of
    /// the filter changes nothing.
    pub fn remove(&mut self, active: &ActiveFilter) {
        let (tags, excluded) = (&mut self.tags, &mut self.excluded_tags);
        let off = Pick::Off;
        match active {
            ActiveFilter::Type(kind) => self.types.retain(|each| each != kind),
            ActiveFilter::Year(_) => self.year = None,
            ActiveFilter::IncludedTag(tag) => pick_id(tags, &tag.label_id, off),
            ActiveFilter::ExcludedTag(tag) => pick_id(excluded, &tag.label_id, off),
            ActiveFilter::Author(each) => pick_id(&mut self.authors, &each.label_id, off),
            ActiveFilter::Sensitive(class) => self.sensitive.retain(|each| each != class),
        }
    }

    /// Every value the list is filtered by, one per chip: types, year, included tags, excluded
    /// tags, authors, classes. Its length is the count of the filter action (`BOOK-C6`).
    #[must_use]
    pub fn active(&self, names: &Names<'_>) -> Vec<ActiveFilter> {
        let included = names.tags_of(&self.tags).into_iter();
        let excluded = names.tags_of(&self.excluded_tags).into_iter();
        let authors = names.authors_of(&self.authors).into_iter();
        let mut active: Vec<ActiveFilter> = Vec::new();
        active.extend(self.types.iter().copied().map(ActiveFilter::Type));
        active.extend(self.publication().map(ActiveFilter::Year));
        active.extend(included.map(ActiveFilter::IncludedTag));
        active.extend(excluded.map(ActiveFilter::ExcludedTag));
        active.extend(authors.map(ActiveFilter::Author));
        active.extend(self.sensitive.iter().copied().map(ActiveFilter::Sensitive));
        active
    }

    /// The year with its operator, when there is a year.
    #[must_use]
    pub fn publication(&self) -> Option<Publication> {
        let operator = self.operator;
        self.year.map(|year| Publication { year, operator })
    }

    /// Whether the books of `other` are the books of this one: an operator with no year, a logic
    /// over fewer than two ids and the order of the ids ask the server for nothing else.
    #[must_use]
    pub fn asks_the_same(&self, other: &Self) -> bool {
        self.canonical() == other.canonical()
    }

    fn canonical(&self) -> Self {
        let base = Self::default();
        Self {
            year: self.year,
            operator: self.year.map_or(base.operator, |_| self.operator),
            types: self.types.clone(),
            tags: canonical_ids(&self.tags),
            excluded_tags: canonical_ids(&self.excluded_tags),
            authors: canonical_ids(&self.authors),
            sensitive: self.sensitive.clone(),
        }
    }

    /// `query` with this filter. A part with no value is sent as no parameter at all.
    #[must_use]
    pub fn fill(&self, query: ListQuery) -> ListQuery {
        let classes = self.sensitive.iter().map(|each| each.name().to_owned());
        ListQuery {
            publication: self.publication(),
            types: self.types.clone(),
            sensitive_content: classes.collect(),
            tags: self.tags.clone(),
            exclude_tags: self.excluded_tags.clone(),
            authors: self.authors.clone(),
            ..query
        }
    }
}

/// The draft of the filter sheet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Draft {
    /// The filter as edited.
    pub filter: Filter,
    /// The year the last edit of the year asked for, when it is not one the filter takes: the
    /// filter then has no year.
    pub refused_year: Option<u32>,
}

impl Draft {
    /// A draft that starts from `filter`.
    #[must_use]
    pub const fn of(filter: Filter) -> Self {
        Self {
            filter,
            refused_year: None,
        }
    }

    /// Makes one change.
    pub fn edit(&mut self, edit: &FilterEdit) {
        self.refused_year = match edit {
            FilterEdit::Year(year) => year.filter(|year| !YEARS.contains(year)),
            _ => self.refused_year,
        };
        self.filter.edit(edit);
    }
}

/// Puts `value` in or takes it out, keeping the order of `all`.
fn choose<T: Copy + PartialEq>(held: &mut Vec<T>, all: &[T], (value, pick): (T, Pick)) {
    let stays = |each: &T| match pick {
        Pick::Chosen => *each == value || held.contains(each),
        Pick::Off => *each != value && held.contains(each),
    };
    let kept = all.iter().copied().filter(stays).collect();
    *held = kept;
}

/// Puts an id at the end or takes it out. An id chosen again stays where it is, once: the server
/// compares the count of the ids with the count of the matches.
fn pick_id(filter: &mut IdFilter, label: &str, pick: Pick) {
    let held = filter.ids.iter().any(|each| each == label);
    match pick {
        Pick::Chosen if !held => filter.ids.push(label.to_owned()),
        Pick::Chosen => {}
        Pick::Off => filter.ids.retain(|each| each != label),
    }
}

fn canonical_ids(filter: &IdFilter) -> IdFilter {
    let mut ids = filter.ids.clone();
    ids.sort_unstable();
    let logic = if ids.len() > 1 {
        filter.logic
    } else {
        Logic::All
    };
    IdFilter { ids, logic }
}
