//! The mapping of the state of the home screen to what crosses the FFI.

use gatuno_content::BookType;
use gatuno_core::{BookId, ErrorCode};
use gatuno_home::domain as model;

use super::{HomeBookType, HomeRetry, HomeSectionError, HomeState, HomeStatus, HomeVisibility};

fn book() -> model::HomeBook {
    model::HomeBook {
        book_id: BookId::new("123e4567-e89b-12d3-a456-426614174001").expect("id"),
        title: "Akira".to_owned(),
        description: None,
        cover: Some("https://cdn.example/a.webp".to_owned()),
        book_type: Some(BookType::Manhwa),
        total_chapters: Some(3),
    }
}

#[test]
fn a_new_state_maps_to_loading_sections_and_a_hidden_continue_reading() {
    let state = HomeState::from(&model::State::first(model::Section::hidden(None)));
    let seen = (
        state.featured.visibility,
        state.latest_updates.visibility,
        state.continue_reading.visibility,
        state.status,
    );
    let wanted = (
        HomeVisibility::Loading,
        HomeVisibility::Loading,
        HomeVisibility::Hidden,
        HomeStatus::Loading,
    );
    assert_eq!(seen, wanted);
}

#[test]
fn a_section_keeps_its_books_its_error_and_its_sort() {
    let section = model::Section::loading(Some(model::Sort::LATEST_UPDATES))
        .loaded(vec![book()])
        .failed(model::SectionError::Failed(ErrorCode::ServerError));
    let mapped = super::HomeSection::from(&section);
    let seen = (
        mapped.visibility,
        mapped.books.first().and_then(|each| each.book_type),
        mapped.error,
        mapped.sort.map(|sort| sort.field),
    );
    let wanted = (
        HomeVisibility::Shown,
        Some(HomeBookType::Manhwa),
        Some(HomeSectionError::Failed {
            code: ErrorCode::ServerError,
        }),
        Some(super::HomeSortField::UpdatedAt),
    );
    assert_eq!(seen, wanted);
}

#[test]
fn every_status_maps() {
    let statuses = [
        model::Status::Ready,
        model::Status::Empty,
        model::Status::OfflineNothingSaved,
        model::Status::Failed(ErrorCode::Transient),
    ];
    let mapped = statuses.map(HomeStatus::from);
    let wanted = [
        HomeStatus::Ready,
        HomeStatus::Empty,
        HomeStatus::OfflineNothingSaved,
        HomeStatus::Failed {
            code: ErrorCode::Transient,
        },
    ];
    assert_eq!(mapped, wanted);
}

#[test]
fn a_retry_that_runs_maps_on_its_section() {
    let mut section =
        model::Section::loading(None).failed(model::SectionError::Failed(ErrorCode::ServerError));
    let idle = super::HomeSection::from(&section).retry;
    section.retried();
    let running = super::HomeSection::from(&section).retry;
    assert_eq!((idle, running), (HomeRetry::Idle, HomeRetry::Running));
}
