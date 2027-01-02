//! The position another device saved last, for the chapter that is open (`READ-C31`, #943).
//!
//! The chapter opens from the local row with no wait, and a run starts beside it. A position of
//! the server that arrives within [`FOLLOW_WINDOW`] of the chapter being shown moves it there,
//! unless the user moved meanwhile. After that nothing moves it. A chapter whose destination gave
//! the page, as one restored after process death does, stays where it is.

use gatuno_content::ChapterKind;
use gatuno_progress::{Elsewhere, Held};
use tokio::time::Instant;

use crate::application::reporting::{Reporter, User};
use crate::domain::{ContentType, FOLLOW_WINDOW, Following, Loaded, State};

/// Whether a position of the server may still move the chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Open {
    /// It was opened with no page, at this moment.
    Since(Instant),
    /// The destination gave the page.
    AtGivenPage,
}

impl Open {
    fn may_move(self, reporter: &Reporter) -> bool {
        matches!(self, Self::Since(shown)
            if shown.elapsed() <= FOLLOW_WINDOW && reporter.user() == User::Still)
    }
}

/// Takes `news` for the chapter in `state`: when it may move, the reporter and the state go to
/// its page. Whether the state changed.
pub(super) fn apply(
    state: &mut State,
    (open, reporter): (Open, &Reporter),
    news: Elsewhere,
) -> bool {
    let State::Loaded(loaded) = state else {
        return false;
    };
    let Some(page) = page_of(loaded, news).filter(|_| open.may_move(reporter)) else {
        return false;
    };
    reporter.moved_to(page);
    loaded.show_at(page);
    true
}

/// The page `news` asks for, when it is another one than the chapter is at.
fn page_of(loaded: &Loaded, news: Elsewhere) -> Option<u32> {
    let pages = u32::try_from(loaded.pages.len())
        .ok()
        .filter(|pages| *pages > 0)?;
    let kind = match loaded.content_type {
        ContentType::Image => ChapterKind::Image,
        ContentType::Text => ChapterKind::Text,
        ContentType::Document => return None,
    };
    let chapter = (&loaded.book_id, &loaded.chapter_id);
    let page = news.resume_page_in(chapter, (kind, pages))?;
    (page != loaded.start_page).then_some(page)
}

/// Hands each position of the server to `take`, and then says it was seen: whatever `take` did
/// with it, the next move of the chapter is on the server's position. A move that was held back
/// meanwhile is then saved by `save_held`, so that a reader who stops there loses no page.
pub(super) async fn follow(
    mut following: Box<dyn Following>,
    (take, save_held): (impl Fn(Elsewhere) + Send, impl Fn() + Send),
) {
    while let Some(news) = following.news().await {
        take(news);
        say_seen(&mut *following, &save_held);
    }
}

fn say_seen(following: &mut dyn Following, save_held: &impl Fn()) {
    if following.seen() == Held::Move {
        save_held();
    }
}
