//! The tags and the authors the filter chooses from.

use std::sync::Arc;

use gatuno_content::{IdFilter, Named};

use crate::domain::state::Failure;

/// Which of the two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LabelKind {
    /// The tags, for the included and the excluded ones.
    Tags,
    /// The authors.
    Authors,
}

/// The options of a tag or author filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Options {
    /// The list is loading and none is known.
    Loading,
    /// The list. Shared, because it can hold thousands and the state is copied on each change.
    Ready(Arc<[Named]>),
    /// The list was not loaded; [`Failure::Offline`] is "not saved on this device" (`BOOK-O6`).
    Failed(Failure),
}

impl Options {
    /// The option of the id, when the list is known and has it.
    #[must_use]
    pub fn find(&self, label: &str) -> Option<&Named> {
        match self {
            Self::Ready(options) => options.iter().find(|each| each.identifier == label),
            Self::Loading | Self::Failed(_) => None,
        }
    }
}

/// A tag or an author of the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The id on the server.
    pub label_id: String,
    /// The name, `None` while the list that has it is not known, or when the list the signed-in
    /// user may see does not have it.
    pub name: Option<String>,
}

/// Where the names of the ids come from: the lists known now.
#[derive(Debug, Clone, Copy)]
pub struct Names<'lists> {
    /// The tags.
    pub tags: &'lists Options,
    /// The authors.
    pub authors: &'lists Options,
}

impl Names<'_> {
    /// The tags of a filter, in its order.
    #[must_use]
    pub fn tags_of(&self, filter: &IdFilter) -> Vec<Label> {
        labels_of(self.tags, filter)
    }

    /// The authors of a filter, in its order.
    #[must_use]
    pub fn authors_of(&self, filter: &IdFilter) -> Vec<Label> {
        labels_of(self.authors, filter)
    }
}

fn labels_of(options: &Options, filter: &IdFilter) -> Vec<Label> {
    let label = |label: &String| Label {
        label_id: label.clone(),
        name: options.find(label).map(|each| each.name.clone()),
    };
    filter.ids.iter().map(label).collect()
}
