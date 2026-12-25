//! The filter commands: the draft of the sheet against the applied filter (`BOOK-C5`, `BOOK-C6`).
//!
//! The list follows the applied filter only. A draft exists while the sheet is open; the search,
//! the sort, a refresh and the pages go on without it. Every function runs under the lock of the
//! commands and touches memory only.

use std::sync::Arc;

use gatuno_content::SensitiveContent;

use super::options::load_for_sheet;
use super::screen::{Current, Keep, Shared, restart};
use crate::domain::{
    ActiveFilter, Draft, Filter, FilterEdit, Options, Pick, SensitiveClass, Sheet, State, TagPick,
};

/// Writes what the state says of the query, the filter and the intent. Everything that changes
/// one of them ends here, in the same change of the state as the books it empties.
pub(super) fn show(state: &mut State, current: &Current) {
    let names = current.shelves.names();
    state.query.clone_from(&current.query);
    state.active = current.query.filter.active(&names);
    state.sheet = current.draft.as_ref().map(|draft| Sheet {
        chosen: draft.filter.active(&names),
        draft: draft.filter.clone(),
        tags: names.tags.clone(),
        authors: names.authors.clone(),
        options_revision: current.shelves.revision(),
        classes: offered(current.rule),
        refused_year: draft.refused_year,
    });
    state.focus = current.focus;
    state.applied_launch = current.applied;
}

fn offered(rule: SensitiveContent) -> Vec<SensitiveClass> {
    match rule {
        SensitiveContent::Shown => SensitiveClass::ALL.to_vec(),
        SensitiveContent::Hidden => Vec::new(),
    }
}

/// Shows the filter again when no book changes with it.
pub(super) fn redraw(shared: &Shared, current: &Current) {
    shared.state.send_modify(|state| show(state, current));
}

/// Opens the sheet on a copy of the applied filter. An open sheet keeps its draft.
pub(super) fn open(shared: &Arc<Shared>, current: &mut Current) {
    if current.draft.is_none() {
        current.draft = Some(Draft::of(current.query.filter.clone()));
        load_for_sheet(shared, current);
        redraw(shared, current);
    }
}

/// Changes the draft. With no sheet open, or for an option that is not on offer, nothing changes.
pub(super) fn edit(shared: &Shared, current: &mut Current, edit: &FilterEdit) {
    let Some(mut draft) = current.draft.clone() else {
        return;
    };
    if is_offered(current, &draft.filter, edit) {
        draft.edit(edit);
        replace_draft(shared, current, Some(draft));
    }
}

/// Whether the draft may take `edit`. An option can always be taken out; one is put in only while
/// it is on offer, so an id the server does not know never makes it refuse the whole list.
fn is_offered(current: &Current, draft: &Filter, edit: &FilterEdit) -> bool {
    let names = current.shelves.names();
    match edit {
        FilterEdit::Tag(tag, TagPick::Included | TagPick::Excluded) => {
            let held = [&draft.tags, &draft.excluded_tags];
            knows(names.tags, tag) || held.iter().any(|each| each.ids.contains(tag))
        }
        FilterEdit::Author(author, Pick::Chosen) => knows(names.authors, author),
        FilterEdit::Sensitive(_, Pick::Chosen) => current.rule == SensitiveContent::Shown,
        FilterEdit::Tag(_, TagPick::Off)
        | FilterEdit::Author(_, Pick::Off)
        | FilterEdit::Sensitive(_, Pick::Off)
        | FilterEdit::Year(_)
        | FilterEdit::Operator(_)
        | FilterEdit::Type(..)
        | FilterEdit::TagLogic(_)
        | FilterEdit::ExcludedTagLogic(_)
        | FilterEdit::AuthorLogic(_) => true,
    }
}

fn knows(options: &Options, label: &str) -> bool {
    options.find(label).is_some()
}

/// Empties the draft; the list stays as it is until Apply.
pub(super) fn clear(shared: &Shared, current: &mut Current) {
    if current.draft.is_some() {
        replace_draft(shared, current, Some(Draft::default()));
    }
}

/// Closes the sheet and forgets the draft.
pub(super) fn cancel(shared: &Shared, current: &mut Current) {
    replace_draft(shared, current, None);
}

fn replace_draft(shared: &Shared, current: &mut Current, draft: Option<Draft>) {
    if current.draft != draft {
        current.draft = draft;
        redraw(shared, current);
    }
}

/// Applies the draft and closes the sheet.
pub(super) fn apply(shared: &Arc<Shared>, current: &mut Current) {
    if let Some(draft) = current.draft.take() {
        commit(shared, current, draft.filter);
    }
}

/// Takes one value out of the applied filter. An open draft is not changed.
pub(super) fn remove(shared: &Arc<Shared>, current: &mut Current, active: &ActiveFilter) {
    let mut filter = current.query.filter.clone();
    filter.remove(active);
    if filter != current.query.filter {
        commit(shared, current, filter);
    }
}

/// Makes `filter` the applied one: the list restarts once, from page 1, when it asks for other
/// books, and stays (with what it is loading) when it does not.
fn commit(shared: &Arc<Shared>, current: &mut Current, filter: Filter) {
    let same = current.query.filter.asks_the_same(&filter);
    current.query.filter = filter;
    if same {
        redraw(shared, current);
    } else {
        restart(shared, current, Keep::Nothing);
    }
}

/// Follows the sensitive-content setting. Hidden takes the classes off offer, so the chosen ones
/// leave the filter and the draft with them: no chip names a filter that has no effect.
pub(super) fn follow_rule(current: &mut Current, rule: SensitiveContent) {
    current.rule = rule;
    if rule == SensitiveContent::Hidden {
        current.query.filter.sensitive.clear();
        let draft = current.draft.iter_mut();
        draft.for_each(|draft| draft.filter.sensitive.clear());
    }
}
