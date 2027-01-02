//! The request of a page of the chapter list, and what its read marks say of those of this device.

use gatuno_content::{ChapterPage, ChapterQuery, ContentError, Loaded};
use gatuno_core::Ask;
use gatuno_progress::{ReadMark, Scope};

use crate::application::loading::served;
use crate::application::shared::{Shared, locked};
use crate::domain::taken_back;

/// Asks for a page. A mark the server had before it was asked gives way to what the server
/// answers; the cache answers what was known before, so nothing gives way to it.
pub(super) async fn chapters(
    shared: &Shared,
    query: &ChapterQuery,
    ask: Ask,
) -> Result<Loaded<ChapterPage>, ContentError> {
    let scope = locked(&shared.inner).scope.as_ref().map(Scope::new);
    let held = scope.map(|scope| (marks_of(shared, &scope), scope));
    let loaded = shared.ports.library.chapters(query, ask).await;
    if let (Ok(found), Some(held)) = (&loaded, &held) {
        give_way(shared, held, found);
    }
    loaded
}

fn marks_of(shared: &Shared, scope: &Scope) -> Vec<ReadMark> {
    shared.ports.readings.of_book(scope, &shared.book).marks
}

fn give_way(shared: &Shared, (sent, scope): &(Vec<ReadMark>, Scope), found: &Loaded<ChapterPage>) {
    let gone = served(found).map(|page| taken_back(sent, page));
    let gone = gone.unwrap_or_default();
    if !gone.is_empty() {
        shared.ports.readings.forget(scope, &gone);
    }
}
