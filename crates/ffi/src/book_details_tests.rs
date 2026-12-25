//! The mapping of the downloads of the book details screen to what crosses the FFI.

use gatuno_book_details::domain as model;
use gatuno_core::ErrorCode;
use gatuno_downloads::{ByteCount, Failure, Request, Setting};

use super::{
    BookDetailsAction, BookDetailsDownloadAll, BookDetailsDownloadFailure, BookDetailsDownloads,
    BookDetailsNotice, BookDetailsPhase, BookDetailsPick, BookDetailsRemoval, BookDetailsSelection,
    BookDetailsStrip, BookDetailsTap,
};
use crate::downloads::AutomaticDownload;

const REMOVAL: model::Removal = model::Removal {
    chapters: 2,
    size: ByteCount::new(300),
};

/// Asserts that the first of each pair crosses as the second.
fn crosses<T: Copy, U: From<T> + PartialEq + std::fmt::Debug>(pairs: &[(T, U)]) {
    for (own, crossed) in pairs {
        assert_eq!(&U::from(*own), crossed);
    }
}

#[test]
fn each_action_crosses_as_itself_and_back() {
    let pairs = [
        (Request::Download, BookDetailsAction::Download),
        (Request::Pause, BookDetailsAction::Pause),
        (Request::Resume, BookDetailsAction::Resume),
        (Request::Retry, BookDetailsAction::Retry),
        (Request::Delete, BookDetailsAction::Delete),
    ];
    for (asked, action) in pairs {
        assert_eq!(BookDetailsAction::from(asked), action);
        assert_eq!(Request::from(action), asked);
    }
}

#[test]
fn a_tap_keeps_its_action_its_reason_and_its_size() {
    let pairs = [
        (
            model::Tap::Ask(Request::Resume),
            BookDetailsTap::Ask {
                action: BookDetailsAction::Resume,
            },
        ),
        (
            model::Tap::FailedOptions(Failure::StorageFull),
            BookDetailsTap::FailedOptions {
                reason: BookDetailsDownloadFailure::StorageFull,
            },
        ),
        (
            model::Tap::DoneOptions(ByteCount::new(7)),
            BookDetailsTap::DoneOptions { size_bytes: 7 },
        ),
    ];
    crosses(&pairs);
}

#[test]
fn each_phase_crosses_as_itself() {
    let phases = [
        (
            model::Phase::Downloading { chapters: 4 },
            BookDetailsPhase::Downloading { chapters: 4 },
        ),
        (
            model::Phase::WaitingForUnmeteredNetwork,
            BookDetailsPhase::WaitingForUnmeteredNetwork,
        ),
        (
            model::Phase::WaitingForConnection,
            BookDetailsPhase::WaitingForConnection,
        ),
        (
            model::Phase::Paused { chapters: 5 },
            BookDetailsPhase::Paused { chapters: 5 },
        ),
        (
            model::Phase::Failed { chapters: 6 },
            BookDetailsPhase::Failed { chapters: 6 },
        ),
        (model::Phase::Done, BookDetailsPhase::Done),
    ];
    crosses(&phases);
}

#[test]
fn each_notice_crosses_as_itself() {
    let notices = [
        (model::Notice::SignInNeeded, BookDetailsNotice::SignInNeeded),
        (model::Notice::ServerNeeded, BookDetailsNotice::ServerNeeded),
        (
            model::Notice::Incomplete { chapters: 3 },
            BookDetailsNotice::Incomplete { chapters: 3 },
        ),
        (
            model::Notice::ListCutShort {
                listed: 200,
                total: 250,
            },
            BookDetailsNotice::ListCutShort {
                listed: 200,
                total: 250,
            },
        ),
        (
            model::Notice::Failed(ErrorCode::ServerError),
            BookDetailsNotice::Shared {
                code: ErrorCode::ServerError,
            },
        ),
    ];
    crosses(&notices);
}

#[test]
fn each_pick_and_each_availability_cross_as_themselves() {
    let picks = [
        (model::Pick::Unavailable, BookDetailsPick::Unavailable),
        (model::Pick::Unpicked, BookDetailsPick::Unpicked),
        (model::Pick::Picked, BookDetailsPick::Picked),
    ];
    crosses(&picks);
    let whole = [
        (
            model::DownloadAll::Available,
            BookDetailsDownloadAll::Available,
        ),
        (model::DownloadAll::Listing, BookDetailsDownloadAll::Listing),
        (
            model::DownloadAll::NeedsServer,
            BookDetailsDownloadAll::NeedsServer,
        ),
    ];
    crosses(&whole);
}

const SHELF: model::Shelf = model::Shelf {
    strip: Some(model::Strip {
        done: 1,
        total: Some(9),
        size: ByteCount::new(200),
        phase: model::Phase::Done,
        finished: 3,
        planned: 8,
        action: Some(Request::Pause),
    }),
    selected: Some(model::Selected {
        chapters: 10,
        download: 11,
        pause: 12,
        resume: 13,
        retry: 14,
        removal: Some(REMOVAL),
    }),
    download_all: model::DownloadAll::Listing,
    removal: Some(REMOVAL),
    automatic: Setting::Enabled,
    notice: Some(model::Notice::SignInNeeded),
};

const CROSSED_REMOVAL: BookDetailsRemoval = BookDetailsRemoval {
    chapters: 2,
    size_bytes: 300,
};

const CROSSED: BookDetailsDownloads = BookDetailsDownloads {
    strip: Some(BookDetailsStrip {
        downloaded: 1,
        total: Some(9),
        size_bytes: 200,
        phase: BookDetailsPhase::Done,
        files_finished: 3,
        files_planned: 8,
        action: Some(BookDetailsAction::Pause),
    }),
    selection: Some(BookDetailsSelection {
        chapters: 10,
        to_download: 11,
        to_pause: 12,
        to_resume: 13,
        to_retry: 14,
        removal: Some(CROSSED_REMOVAL),
    }),
    download_all: BookDetailsDownloadAll::Listing,
    removal: Some(CROSSED_REMOVAL),
    automatic: AutomaticDownload::Enabled,
    notice: Some(BookDetailsNotice::SignInNeeded),
};

#[test]
fn the_downloads_of_the_book_keep_every_count_in_its_place() {
    assert_eq!(BookDetailsDownloads::from(&SHELF), CROSSED);
}
