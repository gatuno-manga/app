//! The mapping of the downloads page to what crosses the FFI.

use gatuno_core::BookId;
use gatuno_downloads::{BookHolding, ByteCount, Failure, Progress, State};
use gatuno_library::domain as model;

use super::{
    DownloadsContent, DownloadsPageState, DownloadsPhase, DownloadsRoom, DownloadsStanding,
};
use crate::book_details::BookDetailsDownloadFailure;

const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";

fn page() -> model::Page {
    let mut holding = BookHolding::empty(BookId::new(BOOK).expect("id"));
    holding.add((State::Running(Progress::new(3, 8)), 2), ByteCount::new(40));
    holding.add((State::Failed(Failure::TimedOut), 1), ByteCount::new(2));
    let seen = model::Seen {
        viewer: model::Viewer::of(None),
        free: Some(ByteCount::new(9)),
        notice: Some(model::Notice::Incomplete { chapters: 4 }),
    };
    let item = model::Item {
        holding,
        face: None,
    };
    model::Page::of(&[item], seen)
}

#[test]
fn a_page_keeps_its_counts_sizes_and_reasons() {
    let content = DownloadsContent::from(&page());
    let now = content.now.expect("now");
    assert_eq!(
        (now.phase, now.chapters, now.finished, now.planned),
        (DownloadsPhase::Downloading, 2, 3, 8)
    );
    let row = content.books.first().expect("row");
    assert_eq!(row.standing, DownloadsStanding::Downloading { chapters: 2 });
    assert_eq!((row.bytes, row.offers.pause, row.offers.retry), (42, 2, 1));
    let failed = content.attention.expect("attention");
    assert_eq!(failed.reason, Some(BookDetailsDownloadFailure::TimedOut));
    let space = (content.space.used_bytes, content.space.free_bytes);
    assert_eq!(space, (42, Some(9)));
    assert_eq!(content.space.room, DownloadsRoom::Low);
    assert_eq!((content.removal.chapters, content.removal.bytes), (3, 42));
}

#[test]
fn a_page_says_whose_it_is_with_a_mark() {
    let content = DownloadsContent::from(&page());
    assert_eq!(content.viewer, model::Viewer::of(None).get());
}

#[test]
fn every_state_maps() {
    let (loading, failed) = (model::State::Loading, model::State::Failed);
    assert_eq!(
        DownloadsPageState::from(&loading),
        DownloadsPageState::Loading
    );
    assert_eq!(
        DownloadsPageState::from(&failed),
        DownloadsPageState::Failed
    );
    let loaded = DownloadsPageState::from(&model::State::Loaded(Box::new(page())));
    assert!(matches!(loaded, DownloadsPageState::Loaded { .. }));
}
