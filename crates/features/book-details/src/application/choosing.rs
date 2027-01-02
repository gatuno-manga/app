//! The one language the chapters of a book are listed in (#1044).

use std::sync::Arc;

use gatuno_core::Ask;

use crate::application::loading::{self, Job};
use crate::application::shared::{Inner, Shared, locked};

/// Lists `language` alone from now on, none for every language, and keeps the choice. It runs on
/// the main thread: it changes memory and starts tasks.
pub(super) fn choose(shared: &Arc<Shared>, inner: &mut Inner, language: Option<String>) {
    let shown = inner.is_open() && inner.data.book.is_some();
    if !shown || inner.data.language == language {
        return;
    }
    inner.data.language = language;
    // The first chapter is of the languages listed, and a lookup of the list before is not
    // of this one.
    Arc::make_mut(&mut inner.data.learned).forget_first();
    inner.data.rearm();
    inner.data.drop_list();
    loading::launch(shared, inner, Job::Page(None, Ask::Saved));
    let _kept = shared.runtime.spawn(keep(Arc::clone(shared)));
}

/// Writes the choice, the one of now: it is the user's, so a screen that closes meanwhile does
/// not drop it. Nothing is written once the session moved on.
async fn keep(shared: Arc<Shared>) {
    let _turn = shared.choosing.lock().await;
    let (scope, language) = {
        let inner = locked(&shared.inner);
        (inner.scope.clone(), inner.data.language.clone())
    };
    let Some(scope) = scope else {
        return;
    };
    shared
        .ports
        .library
        .choose_language(&scope, (&shared.book, language.as_deref()));
}
