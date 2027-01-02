//! The lookups of what the pages do not say: the first chapter of the book (the pages shown may
//! be descending, or a part), the chapter after a completed one, and whether a chapter that is
//! not listed can be opened.

use std::sync::Arc;

use gatuno_content::{Chapter, ChapterPage, ChapterQuery, ContentError, Loaded, Order};
use gatuno_core::{Ask as Attempt, ChapterId, ErrorCode};
use tokio::sync::watch;

use crate::application::asking;
use crate::application::list::correct;
use crate::application::loading::{learn_page, served};
use crate::application::shared::{Data, Miss, Shared, Wanted};
use crate::domain::Ask;

/// Looks up what the join wants, one thing at a time. A wish that changes drops the lookup of the
/// one before.
pub(super) async fn resolve(shared: Arc<Shared>, mut wishes: watch::Receiver<Wanted>) {
    let mut wanted = wishes.borrow_and_update().clone();
    while let Some(next) = serve(&shared, &wanted, &mut wishes).await {
        wanted = next;
    }
}

/// Looks `wanted` up and waits for the next wish; `None` when there will be none.
async fn serve(
    shared: &Shared,
    wanted: &Wanted,
    wishes: &mut watch::Receiver<Wanted>,
) -> Option<Wanted> {
    let looking = async {
        look(shared, wanted).await;
        std::future::pending::<()>().await;
    };
    tokio::select! {
        changed = wishes.changed() => changed.ok()?,
        () = looking => (),
    }
    Some(wishes.borrow_and_update().clone())
}

async fn look(shared: &Shared, wanted: &Wanted) {
    match &wanted.ask {
        Ask::Nothing => (),
        Ask::First => look_for_first(shared, wanted).await,
        Ask::Chapter(chapter) => look_at(shared, wanted, chapter).await,
        Ask::Languages(chapters) => look_for_languages(shared, wanted, chapters).await,
    }
}

async fn look_for_first(shared: &Shared, wanted: &Wanted) {
    // Of the languages listed, ascending whatever the order shown.
    let mut query = shared.query(None);
    query.order = Order::Asc;
    let loaded = asking::chapters(shared, &query, Attempt::Saved).await;
    shared.update(|data| take_first(data, wanted, (query, loaded)));
}

/// Learns the first chapter of the languages listed; a lookup of those listed before says
/// nothing of these.
fn take_first(
    data: &mut Data,
    wanted: &Wanted,
    (query, loaded): (ChapterQuery, Result<Loaded<ChapterPage>, ContentError>),
) {
    if data.language == query.language_code {
        let learned = loaded.map(|found| learn_page(data, &query, &found));
        settle(data, wanted, learned);
    }
}

async fn look_at(shared: &Shared, wanted: &Wanted, chapter: &ChapterId) {
    let loaded = shared.ports.library.chapter(chapter).await;
    shared.update(|data| {
        let learned = loaded.map(|found| learn_chapter(data, &found));
        settle(data, wanted, learned);
    });
}

async fn look_for_languages(shared: &Shared, wanted: &Wanted, chapters: &[ChapterId]) {
    let found = shared.ports.library.chapters_by_ids(chapters).await;
    shared.update(|data| take_languages(data, wanted, (chapters, found)));
}

/// Learns the languages answered. A chapter the server does not give is not asked for again
/// until a Retry.
fn take_languages(
    data: &mut Data,
    wanted: &Wanted,
    (asked, found): (&[ChapterId], Result<Vec<Chapter>, ContentError>),
) {
    let learned = found.and_then(|chapters| {
        Arc::make_mut(&mut data.tongues).learn(&chapters);
        let all = asked.iter().all(|each| data.tongues.knows(each));
        let missing = ContentError::Failed(ErrorCode::NotFound);
        all.then_some(Some(())).ok_or(missing)
    });
    settle(data, wanted, learned);
}

/// Learns a chapter the server answered; none when the cache did, which is no answer.
fn learn_chapter(data: &mut Data, found: &Loaded<Chapter>) -> Option<()> {
    let chapter = served(found)?;
    Arc::make_mut(&mut data.learned).take_chapter(chapter);
    correct(&mut data.list, chapter);
    Some(())
}

/// Notes a lookup that learned nothing, in the round it was asked in.
fn settle(data: &mut Data, wanted: &Wanted, learned: Result<Option<()>, ContentError>) {
    let miss = match learned {
        Ok(Some(())) => return,
        // The cache answers only when the server does not.
        Ok(None) | Err(ContentError::Offline | ContentError::Failed(ErrorCode::Transient)) => {
            Miss::Silent
        }
        Err(ContentError::Failed(_)) => Miss::Failed,
    };
    if data.round == wanted.round {
        data.missed.insert(wanted.ask.clone(), miss);
    }
}

#[cfg(test)]
mod tests {
    use gatuno_content::{ChapterPage, ChapterQuery, Loaded, Origin};
    use gatuno_core::BookId;

    use super::{Data, Wanted, take_first};
    use crate::domain::First;

    /// The answer of a server with no chapter, to a lookup of `asked`.
    fn take(listed: Option<&str>, asked: Option<&str>) -> First {
        let mut data = Data::empty();
        data.language = listed.map(str::to_owned);
        let book = BookId::new("123e4567-e89b-12d3-a456-426614174001").expect("id");
        let mut query = ChapterQuery::new(book);
        query.language_code = asked.map(str::to_owned);
        let value = ChapterPage {
            chapters: Vec::new(),
            next_cursor: None,
            available_languages: Vec::new(),
        };
        let found = Loaded {
            value,
            origin: Origin::Server,
        };
        take_first(&mut data, &Wanted::default(), (query, Ok(found)));
        data.learned.first().clone()
    }

    #[test]
    fn a_lookup_of_the_languages_listed_before_says_nothing_of_these() {
        assert_eq!(take(Some("en"), Some("en")), First::Nothing);
        assert_eq!(take(Some("pt-BR"), Some("en")), First::Unknown);
    }
}
