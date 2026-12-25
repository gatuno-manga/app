//! The mapping of the state of the settings hub to what crosses the FFI. The commands
//! are tested over the built core, in `start/tests.rs`.

use gatuno_core::ErrorCode;
use gatuno_preferences as preferences;
use gatuno_settings::domain::{self as model, WriteError};

use super::{
    AppTheme, SensitiveContent, SettingsCard, SettingsEntry, SettingsHubState, SettingsWriteError,
};
use crate::preferences::ReaderValues;

fn state(card: model::Card) -> model::State {
    model::State {
        card,
        entries: vec![
            model::Entry::Security,
            model::Entry::BookRequests,
            model::Entry::Appearance,
            model::Entry::Reading,
            model::Entry::AppLock,
            model::Entry::DownloadRules,
            model::Entry::Server,
            model::Entry::About,
        ],
        theme: AppTheme::Dracula,
        sensitive_content: SensitiveContent::Shown,
        reader: preferences::ReaderValues::default(),
        server_host: Some("manga.example".to_owned()),
    }
}

fn known() -> model::Card {
    model::Card::Known(model::Known {
        display_name: "Ana".to_owned(),
        email: "ana@example.com".to_owned(),
        avatar_url: Some("https://cdn.example/a.png".to_owned()),
    })
}

#[test]
fn every_field_of_the_state_crosses() {
    let wanted = SettingsHubState {
        card: SettingsCard::Known {
            display_name: "Ana".to_owned(),
            email: "ana@example.com".to_owned(),
            avatar_url: Some("https://cdn.example/a.png".to_owned()),
        },
        entries: vec![
            SettingsEntry::Security,
            SettingsEntry::BookRequests,
            SettingsEntry::Appearance,
            SettingsEntry::Reading,
            SettingsEntry::AppLock,
            SettingsEntry::DownloadRules,
            SettingsEntry::Server,
            SettingsEntry::About,
        ],
        theme: AppTheme::Dracula,
        sensitive_content: SensitiveContent::Shown,
        reader: ReaderValues::from(preferences::ReaderValues::default()),
        server_host: Some("manga.example".to_owned()),
    };
    assert_eq!(SettingsHubState::from(&state(known())), wanted);
}

#[test]
fn a_card_with_nothing_to_show_maps() {
    let cards = [model::Card::Guest, model::Card::Unnamed];
    let mapped = cards.map(|card| SettingsCard::from(&card));
    assert_eq!(mapped, [SettingsCard::Guest, SettingsCard::Unnamed]);
}

#[test]
fn every_failure_maps() {
    let failures = [
        WriteError::NotWritten,
        WriteError::Unreadable,
        WriteError::Stopped,
    ];
    let wanted = [
        SettingsWriteError::NotWritten,
        SettingsWriteError::Unreadable,
        SettingsWriteError::Shared {
            code: ErrorCode::Transient,
        },
    ];
    assert_eq!(failures.map(SettingsWriteError::from), wanted);
}

#[test]
fn the_debug_text_of_a_state_has_neither_the_name_nor_the_email() {
    let text = format!("{:?}", SettingsHubState::from(&state(known())));
    assert!(!text.contains("Ana") && !text.contains("example.com"));
}
